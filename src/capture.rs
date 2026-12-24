use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use windows_sys::Win32::Foundation::{
    BOOL, HANDLE, HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BI_BITFIELDS, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CAPTUREBLT,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GetDC,
    HBITMAP, HDC, HGDIOBJ, InvalidateRect, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_UNICODETEXT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_ESCAPE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumThreadWindows,
    GWL_STYLE, GWLP_USERDATA, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowLongW,
    GetWindowThreadProcessId, HWND_TOPMOST, IDC_CROSS, IsIconic, IsWindow, IsWindowVisible,
    LoadCursorW, MSG, PostQuitMessage, RegisterClassExW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE,
    SWP_SHOWWINDOW, SendMessageW, SetCursor, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TranslateMessage, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSEXW, WS_CAPTION,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::i18n::{self, UiLocale};
use crate::ocr::is_ocr_model_ready;
use crate::tray::{OcrTriggerSource, WM_UPDATE_TRAY_COUNTDOWN};

const OVERLAY_WINDOW_CLASS_NAME: &str = "AzureTranslatorToolCaptureOverlay_v1";
const OVERLAY_WINDOW_TITLE: &str = "AzureTranslatorToolCaptureOverlay";
const MIN_SELECTION_SIZE_PX: i32 = 6;

// Selection border color: #3B82F6 -> BGRA [0xF6, 0x82, 0x3B, 0xFF]
const BORDER_BGRA: [u8; 4] = [0xF6, 0x82, 0x3B, 0xFF];
const BORDER_THICKNESS_PX: usize = 2;

fn encode_utf16_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn hwnd_from_raw(raw: isize) -> HWND {
    raw as HWND
}

#[derive(Debug)]
pub enum CaptureOutcomeEvent {
    MissingModels,
    Captured {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        source: OcrTriggerSource,
    },
    Canceled {
        source: OcrTriggerSource,
        restore_window: bool,
    },
    Failed {
        source: OcrTriggerSource,
        error: String,
    },
}

/// Thread-safe coordinator shared between `TrayHandle` (Win32 helper thread) and `TranslatorApp` (UI thread).
pub struct CaptureController {
    main_hwnd_raw: isize,
    helper_hwnd: Arc<AtomicIsize>,
    window_hidden: Arc<AtomicBool>,
    exit_requested: Arc<AtomicBool>,
    capture_active: AtomicBool,
    countdown_cancel: AtomicBool,
    countdown_remaining: AtomicU32,
    app_dir_override: Option<PathBuf>,
    active_ocr_model_id: Arc<Mutex<String>>,
    egui_ctx: egui::Context,
    evt_tx: Sender<CaptureOutcomeEvent>,
}

impl CaptureController {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        main_hwnd_raw: isize,
        helper_hwnd: Arc<AtomicIsize>,
        window_hidden: Arc<AtomicBool>,
        exit_requested: Arc<AtomicBool>,
        app_dir_override: Option<PathBuf>,
        active_ocr_model_id: Arc<Mutex<String>>,
        egui_ctx: egui::Context,
        evt_tx: Sender<CaptureOutcomeEvent>,
    ) -> Arc<Self> {
        Arc::new(Self {
            main_hwnd_raw,
            helper_hwnd,
            window_hidden,
            exit_requested,
            capture_active: AtomicBool::new(false),
            countdown_cancel: AtomicBool::new(false),
            countdown_remaining: AtomicU32::new(0),
            app_dir_override,
            active_ocr_model_id,
            egui_ctx,
            evt_tx,
        })
    }

    pub fn window_hidden_arc(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.window_hidden)
    }

    pub fn set_active_ocr_model_id(&self, model_id: String) {
        let mut guard = self
            .active_ocr_model_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = model_id;
    }

    pub fn active_ocr_model_id(&self) -> String {
        self.active_ocr_model_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn active_countdown_secs(&self) -> u32 {
        self.countdown_remaining.load(Ordering::SeqCst)
    }

    pub fn cancel_countdown(&self) {
        self.countdown_cancel.store(true, Ordering::SeqCst);
    }

    /// Starts a screen capture session (immediate or `delay_secs` countdown) on a dedicated background thread.
    pub fn trigger_capture(
        self: &Arc<Self>,
        delay_secs: u32,
        source: OcrTriggerSource,
        locale: UiLocale,
    ) {
        let main_hwnd = hwnd_from_raw(self.main_hwnd_raw);

        // Fast-fail pre-flight check: if the active OCR model profile is missing/not ready,
        // do NOT hide the window or start the overlay.
        let active_model_id = self.active_ocr_model_id();
        if !is_ocr_model_ready(self.app_dir_override.as_deref(), &active_model_id) {
            unsafe {
                safe_wake_main_hwnd(main_hwnd);
            }
            self.window_hidden.store(false, Ordering::SeqCst);
            let _ = self.evt_tx.send(CaptureOutcomeEvent::MissingModels);
            unsafe {
                request_repaint_if_visible(main_hwnd, &self.egui_ctx);
            }
            return;
        }

        if self
            .capture_active
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        self.countdown_cancel.store(false, Ordering::SeqCst);
        let this = Arc::clone(self);

        let _ = thread::Builder::new()
            .name("screen-capture-session".to_string())
            .spawn(move || {
                this.run_capture_session_thread(delay_secs, source, locale);
            });
    }

    fn update_tray_countdown_sync(&self, remaining_secs: u32) {
        self.countdown_remaining
            .store(remaining_secs, Ordering::SeqCst);
        let helper_raw = self.helper_hwnd.load(Ordering::SeqCst);
        if helper_raw != 0 {
            // SAFETY: Synchronous cross-thread `SendMessageW` ensures `Shell_NotifyIconW(NIM_MODIFY)` completes
            // before `BitBlt` snapshots the desktop when `remaining_secs == 0`.
            unsafe {
                SendMessageW(
                    hwnd_from_raw(helper_raw),
                    WM_UPDATE_TRAY_COUNTDOWN,
                    remaining_secs as WPARAM,
                    0,
                );
            }
        }
    }

    fn run_capture_session_thread(
        &self,
        delay_secs: u32,
        source: OcrTriggerSource,
        locale: UiLocale,
    ) {
        struct ActiveGuard<'a>(&'a CaptureController);
        impl Drop for ActiveGuard<'_> {
            fn drop(&mut self) {
                self.0.countdown_remaining.store(0, Ordering::SeqCst);
                self.0.capture_active.store(false, Ordering::SeqCst);
            }
        }
        let _active_guard = ActiveGuard(self);

        let main_hwnd = hwnd_from_raw(self.main_hwnd_raw);
        let was_main_visible = !main_hwnd.is_null()
            && unsafe { IsWindowVisible(main_hwnd) } != 0
            && unsafe { IsIconic(main_hwnd) } == 0;
        let evacuated_siblings =
            unsafe { collect_visible_ui_thread_sibling_windows(self.main_hwnd_raw) };

        // Option 1-A: Evacuate main window and any visible titled sibling winit windows (e.g. Settings)
        // on the UI thread so underlying target apps are uncovered.
        if was_main_visible || !evacuated_siblings.is_empty() {
            self.window_hidden.store(true, Ordering::SeqCst);
            unsafe {
                if was_main_visible {
                    ShowWindow(main_hwnd, SW_HIDE);
                }
                for &sib_hwnd in &evacuated_siblings {
                    ShowWindow(hwnd_from_raw(sib_hwnd), SW_HIDE);
                }
            }
            if delay_secs == 0 {
                thread::sleep(Duration::from_millis(75));
            }
        } else if delay_secs == 0 && source == OcrTriggerSource::TrayMenu {
            thread::sleep(Duration::from_millis(50));
        }

        // Optional 1..=30s live tray icon countdown loop
        if delay_secs > 0 {
            let clamped_secs = delay_secs.clamp(1, 30);
            let deadline = Instant::now() + Duration::from_secs(u64::from(clamped_secs));
            let mut last_shown_sec = 0u32;

            while Instant::now() < deadline {
                let esc_down =
                    (unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE)) } as u16 & 0x8000) != 0;
                if self.countdown_cancel.load(Ordering::SeqCst)
                    || self.exit_requested.load(Ordering::SeqCst)
                    || esc_down
                {
                    self.update_tray_countdown_sync(0);
                    self.finish_canceled(
                        main_hwnd,
                        was_main_visible,
                        &evacuated_siblings,
                        source,
                    );
                    return;
                }

                let rem = deadline.saturating_duration_since(Instant::now());
                let shown = (rem.as_millis().div_ceil(1000) as u32).clamp(1, 99);
                if shown != last_shown_sec {
                    last_shown_sec = shown;
                    self.update_tray_countdown_sync(shown);
                }

                thread::sleep(Duration::from_millis(40));
            }

            // Restore standard blue tray icon synchronously right before `BitBlt`.
            self.update_tray_countdown_sync(0);
        }

        if self.exit_requested.load(Ordering::SeqCst) {
            if !evacuated_siblings.is_empty() {
                unsafe {
                    restore_evacuated_sibling_windows(&evacuated_siblings);
                }
            }
            return;
        }

        match run_virtual_screen_selection_overlay(locale) {
            OverlayOutcome::Cropped {
                width,
                height,
                rgba,
            } => {
                unsafe {
                    safe_wake_main_hwnd(main_hwnd);
                    restore_evacuated_sibling_windows(&evacuated_siblings);
                }
                self.window_hidden.store(false, Ordering::SeqCst);
                let _ = self.evt_tx.send(CaptureOutcomeEvent::Captured {
                    width,
                    height,
                    rgba,
                    source,
                });
                unsafe {
                    request_repaint_if_visible(main_hwnd, &self.egui_ctx);
                }
            }
            OverlayOutcome::Canceled => {
                self.finish_canceled(main_hwnd, was_main_visible, &evacuated_siblings, source);
            }
            OverlayOutcome::Failed(error) => {
                unsafe {
                    safe_wake_main_hwnd(main_hwnd);
                    restore_evacuated_sibling_windows(&evacuated_siblings);
                }
                self.window_hidden.store(false, Ordering::SeqCst);
                let _ = self
                    .evt_tx
                    .send(CaptureOutcomeEvent::Failed { source, error });
                unsafe {
                    request_repaint_if_visible(main_hwnd, &self.egui_ctx);
                }
            }
        }
    }

    fn finish_canceled(
        &self,
        main_hwnd: HWND,
        was_main_visible: bool,
        evacuated_siblings: &[isize],
        source: OcrTriggerSource,
    ) {
        if was_main_visible {
            unsafe {
                safe_wake_main_hwnd(main_hwnd);
                restore_evacuated_sibling_windows(evacuated_siblings);
            }
            self.window_hidden.store(false, Ordering::SeqCst);
            let _ = self.evt_tx.send(CaptureOutcomeEvent::Canceled {
                source,
                restore_window: true,
            });
            unsafe {
                request_repaint_if_visible(main_hwnd, &self.egui_ctx);
            }
        } else if !evacuated_siblings.is_empty() {
            unsafe {
                restore_evacuated_sibling_windows(evacuated_siblings);
            }
            self.window_hidden.store(false, Ordering::SeqCst);
            unsafe {
                request_repaint_if_visible(main_hwnd, &self.egui_ctx);
            }
        }
        // CRITICAL: When `was_main_visible == false` and no sibling windows were evacuated (triggered
        // from hidden tray/hotkey), keep `main_hwnd` hidden in the tray and NEVER call
        // `egui_ctx.request_repaint()` so idle CPU stays at 0%.
    }
}

struct SiblingEnumContext {
    main_hwnd: isize,
    siblings: Vec<isize>,
}

unsafe extern "system" fn enum_ui_thread_sibling_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam as *mut SiblingEnumContext) };
    let raw = hwnd as isize;
    if raw != 0
        && raw != ctx.main_hwnd
        && unsafe { IsWindowVisible(hwnd) } != 0
        && (unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & WS_CAPTION) != 0
    {
        ctx.siblings.push(raw);
    }
    1
}

unsafe fn collect_visible_ui_thread_sibling_windows(main_hwnd: isize) -> Vec<isize> {
    let main_ptr = hwnd_from_raw(main_hwnd);
    if main_ptr.is_null() {
        return Vec::new();
    }
    let ui_thread_id = unsafe { GetWindowThreadProcessId(main_ptr, null_mut()) };
    if ui_thread_id == 0 {
        return Vec::new();
    }
    let mut ctx = SiblingEnumContext {
        main_hwnd,
        siblings: Vec::new(),
    };
    unsafe {
        EnumThreadWindows(
            ui_thread_id,
            Some(enum_ui_thread_sibling_proc),
            (&mut ctx as *mut SiblingEnumContext) as LPARAM,
        );
    }
    ctx.siblings
}

unsafe fn restore_evacuated_sibling_windows(siblings: &[isize]) {
    for &sib_hwnd in siblings {
        let ptr = hwnd_from_raw(sib_hwnd);
        if !ptr.is_null() && unsafe { IsWindow(ptr) } != 0 {
            unsafe {
                ShowWindow(ptr, SW_SHOWNOACTIVATE);
            }
        }
    }
}

unsafe fn safe_wake_main_hwnd(main_hwnd: HWND) {
    if !main_hwnd.is_null() {
        let cmd = if unsafe { IsIconic(main_hwnd) } != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        unsafe {
            ShowWindow(main_hwnd, cmd);
            SetForegroundWindow(main_hwnd);
        }
    }
}

unsafe fn request_repaint_if_visible(main_hwnd: HWND, egui_ctx: &egui::Context) {
    if !main_hwnd.is_null() && unsafe { IsWindowVisible(main_hwnd) } != 0 {
        egui_ctx.request_repaint();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NormRect {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl NormRect {
    fn from_points(a: (i32, i32), b: (i32, i32), max_w: i32, max_h: i32) -> Option<Self> {
        let x0 = a.0.min(b.0).clamp(0, max_w) as usize;
        let y0 = a.1.min(b.1).clamp(0, max_h) as usize;
        let x1 = a.0.max(b.0).clamp(0, max_w) as usize;
        let y1 = a.1.max(b.1).clamp(0, max_h) as usize;
        if x1 > x0 && y1 > y0 {
            Some(Self { x0, y0, x1, y1 })
        } else {
            None
        }
    }

    fn expand_clamped(self, pad: usize, max_w: usize, max_h: usize) -> Self {
        Self {
            x0: self.x0.saturating_sub(pad),
            y0: self.y0.saturating_sub(pad),
            x1: (self.x1 + pad).min(max_w),
            y1: (self.y1 + pad).min(max_h),
        }
    }
}

enum OverlayOutcome {
    Cropped {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    Canceled,
    Failed(String),
}

struct CanvasGdiGuard {
    dc: HDC,
    bmp: HBITMAP,
    old_obj: HGDIOBJ,
}

impl Drop for CanvasGdiGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_null() && !self.old_obj.is_null() {
                SelectObject(self.dc, self.old_obj);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

struct OverlayWindowState {
    vw: i32,
    vh: i32,
    orig_bgra: Vec<u8>,
    dim_bgra: Vec<u8>,
    canvas_dc: HDC,
    canvas_ptr: *mut u8,
    canvas_len: usize,
    drag_start: Option<(i32, i32)>,
    prev_dirty: Option<NormRect>,
    outcome: OverlayOutcome,
}

impl OverlayWindowState {
    unsafe fn update_selection(&mut self, sel: Option<NormRect>) {
        let vw = self.vw as usize;
        let vh = self.vh as usize;
        let canvas = unsafe { std::slice::from_raw_parts_mut(self.canvas_ptr, self.canvas_len) };

        if let Some(dirty) = self.prev_dirty.take() {
            for y in dirty.y0..dirty.y1 {
                let row_start = (y * vw + dirty.x0) * 4;
                let row_end = (y * vw + dirty.x1) * 4;
                canvas[row_start..row_end].copy_from_slice(&self.dim_bgra[row_start..row_end]);
            }
        }

        if let Some(s) = sel {
            for y in s.y0..s.y1 {
                let row_start = (y * vw + s.x0) * 4;
                let row_end = (y * vw + s.x1) * 4;
                canvas[row_start..row_end].copy_from_slice(&self.orig_bgra[row_start..row_end]);
            }

            let outer = s.expand_clamped(BORDER_THICKNESS_PX, vw, vh);
            // Top & bottom border bands
            for y in outer.y0..s.y0 {
                for x in outer.x0..outer.x1 {
                    let i = (y * vw + x) * 4;
                    canvas[i..i + 4].copy_from_slice(&BORDER_BGRA);
                }
            }
            for y in s.y1..outer.y1 {
                for x in outer.x0..outer.x1 {
                    let i = (y * vw + x) * 4;
                    canvas[i..i + 4].copy_from_slice(&BORDER_BGRA);
                }
            }
            // Left & right border bands
            for y in s.y0..s.y1 {
                for x in outer.x0..s.x0 {
                    let i = (y * vw + x) * 4;
                    canvas[i..i + 4].copy_from_slice(&BORDER_BGRA);
                }
                for x in s.x1..outer.x1 {
                    let i = (y * vw + x) * 4;
                    canvas[i..i + 4].copy_from_slice(&BORDER_BGRA);
                }
            }

            self.prev_dirty = Some(outer);
        }
    }
}

fn unpack_signed_lparam_xy(lparam: LPARAM) -> (i32, i32) {
    let raw = lparam as u32;
    let x = i32::from((raw & 0xFFFF) as i16);
    let y = i32::from(((raw >> 16) & 0xFFFF) as i16);
    (x, y)
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut OverlayWindowState;
    if state_ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &mut *state_ptr };

    match msg {
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            unsafe {
                let cursor = LoadCursorW(null_mut(), IDC_CROSS);
                SetCursor(cursor);
            }
            1
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { zeroed() };
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            if !hdc.is_null() {
                let x = ps.rcPaint.left;
                let y = ps.rcPaint.top;
                let w = (ps.rcPaint.right - ps.rcPaint.left).max(0);
                let h = (ps.rcPaint.bottom - ps.rcPaint.top).max(0);
                if w > 0 && h > 0 {
                    unsafe {
                        BitBlt(hdc, x, y, w, h, state.canvas_dc, x, y, SRCCOPY);
                    }
                }
            }
            unsafe {
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (raw_x, raw_y) = unpack_signed_lparam_xy(lparam);
            let pt = (raw_x.clamp(0, state.vw), raw_y.clamp(0, state.vh));
            state.drag_start = Some(pt);
            unsafe {
                SetCapture(hwnd);
                state.update_selection(None);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(start) = state.drag_start {
                let (raw_x, raw_y) = unpack_signed_lparam_xy(lparam);
                let curr = (raw_x.clamp(0, state.vw), raw_y.clamp(0, state.vh));
                let sel = NormRect::from_points(start, curr, state.vw, state.vh);
                unsafe {
                    state.update_selection(sel);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(start) = state.drag_start.take() {
                unsafe {
                    ReleaseCapture();
                }
                let (raw_x, raw_y) = unpack_signed_lparam_xy(lparam);
                let end = (raw_x.clamp(0, state.vw), raw_y.clamp(0, state.vh));
                if let Some(sel) = NormRect::from_points(start, end, state.vw, state.vh)
                    && (sel.x1 - sel.x0) as i32 >= MIN_SELECTION_SIZE_PX
                    && (sel.y1 - sel.y0) as i32 >= MIN_SELECTION_SIZE_PX
                {
                    let crop_w = sel.x1 - sel.x0;
                    let crop_h = sel.y1 - sel.y0;
                    let vw = state.vw as usize;
                    let mut rgba = vec![0u8; crop_w * crop_h * 4];
                    for row in 0..crop_h {
                        let src_y = sel.y0 + row;
                        for col in 0..crop_w {
                            let src_idx = (src_y * vw + (sel.x0 + col)) * 4;
                            let dst_idx = (row * crop_w + col) * 4;
                            rgba[dst_idx] = state.orig_bgra[src_idx + 2]; // R
                            rgba[dst_idx + 1] = state.orig_bgra[src_idx + 1]; // G
                            rgba[dst_idx + 2] = state.orig_bgra[src_idx]; // B
                            rgba[dst_idx + 3] = 255;
                        }
                    }
                    state.outcome = OverlayOutcome::Cropped {
                        width: crop_w as u32,
                        height: crop_h as u32,
                        rgba,
                    };
                    unsafe {
                        DestroyWindow(hwnd);
                    }
                } else {
                    // Accidental click (< 6x6 px): reset selection so user can re-drag cleanly.
                    unsafe {
                        state.update_selection(None);
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            }
            0
        }
        WM_RBUTTONUP => {
            if state.drag_start.take().is_some() {
                unsafe {
                    ReleaseCapture();
                }
            }
            state.outcome = OverlayOutcome::Canceled;
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_KEYDOWN => {
            if (wparam as u16) == VK_ESCAPE {
                if state.drag_start.take().is_some() {
                    unsafe {
                        ReleaseCapture();
                    }
                }
                state.outcome = OverlayOutcome::Canceled;
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn capture_virtual_desktop_bgra(locale: UiLocale) -> Result<(i32, i32, i32, i32, Vec<u8>), String> {
    // SAFETY: Queries multi-monitor physical virtual screen metrics and captures via GDI `BitBlt`.
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return Err(i18n::capture_err_virtual_screen_metrics(locale).to_string());
        }

        let total_bytes = (vw as usize)
            .checked_mul(vh as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| i18n::capture_err_virtual_screen_too_large(locale).to_string())?;

        let screen_dc = GetDC(null_mut());
        if screen_dc.is_null() {
            return Err(i18n::capture_err_get_dc(locale).to_string());
        }

        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(null_mut(), screen_dc);
            return Err(i18n::capture_err_create_compatible_dc(locale).to_string());
        }

        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = vw;
        bmi.bmiHeader.biHeight = -vh; // top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits_ptr: *mut c_void = null_mut();
        let hbm = CreateDIBSection(
            screen_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            null_mut(),
            0,
        );
        if hbm.is_null() || bits_ptr.is_null() {
            if !hbm.is_null() {
                DeleteObject(hbm);
            }
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            return Err(i18n::capture_err_create_dib_section(locale).to_string());
        }

        let old_obj = SelectObject(mem_dc, hbm);
        let blt_ok = BitBlt(
            mem_dc,
            0,
            0,
            vw,
            vh,
            screen_dc,
            vx,
            vy,
            SRCCOPY | CAPTUREBLT,
        );

        let result = if blt_ok != 0 {
            let src = std::slice::from_raw_parts(bits_ptr.cast::<u8>(), total_bytes);
            let mut bgra = src.to_vec();
            for px in bgra.as_chunks_mut::<4>().0.iter_mut() {
                px[3] = 255;
            }
            Ok((vx, vy, vw, vh, bgra))
        } else {
            Err(i18n::capture_err_bitblt(locale).to_string())
        };

        SelectObject(mem_dc, old_obj);
        DeleteObject(hbm);
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);

        result
    }
}

fn run_virtual_screen_selection_overlay(locale: UiLocale) -> OverlayOutcome {
    let (vx, vy, vw, vh, orig_bgra) = match capture_virtual_desktop_bgra(locale) {
        Ok(res) => res,
        Err(err) => return OverlayOutcome::Failed(err),
    };

    let total_bytes = orig_bgra.len();
    let mut dim_bgra = vec![0u8; total_bytes];
    for (src, dst) in orig_bgra
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dim_bgra.as_chunks_mut::<4>().0.iter_mut())
    {
        dst[0] = src[0] >> 1;
        dst[1] = src[1] >> 1;
        dst[2] = src[2] >> 1;
        dst[3] = 255;
    }

    // SAFETY: Allocates double-buffered GDI DIB canvas with RAII cleanup and runs modal overlay message pump.
    unsafe {
        let screen_dc = GetDC(null_mut());
        let canvas_dc = CreateCompatibleDC(screen_dc);
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = vw;
        bmi.bmiHeader.biHeight = -vh; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut canvas_bits: *mut c_void = null_mut();
        let canvas_bmp = CreateDIBSection(
            screen_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut canvas_bits,
            null_mut(),
            0,
        );
        ReleaseDC(null_mut(), screen_dc);

        if canvas_dc.is_null() || canvas_bmp.is_null() || canvas_bits.is_null() {
            if !canvas_bmp.is_null() {
                DeleteObject(canvas_bmp);
            }
            if !canvas_dc.is_null() {
                DeleteDC(canvas_dc);
            }
            return OverlayOutcome::Failed(i18n::capture_err_overlay_canvas(locale).to_string());
        }

        let old_obj = SelectObject(canvas_dc, canvas_bmp);
        let _canvas_guard = CanvasGdiGuard {
            dc: canvas_dc,
            bmp: canvas_bmp,
            old_obj,
        };

        let canvas_slice = std::slice::from_raw_parts_mut(canvas_bits.cast::<u8>(), total_bytes);
        canvas_slice.copy_from_slice(&dim_bgra);

        let class_w = encode_utf16_null(OVERLAY_WINDOW_CLASS_NAME);
        let title_w = encode_utf16_null(OVERLAY_WINDOW_TITLE);
        let hinstance: HINSTANCE = GetModuleHandleW(null());
        let cursor = LoadCursorW(null_mut(), IDC_CROSS);

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: cursor,
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_w.as_ptr(),
            hIconSm: null_mut(),
        };
        let _ = RegisterClassExW(&wc);

        let mut state = Box::new(OverlayWindowState {
            vw,
            vh,
            orig_bgra,
            dim_bgra,
            canvas_dc,
            canvas_ptr: canvas_bits.cast::<u8>(),
            canvas_len: total_bytes,
            drag_start: None,
            prev_dirty: None,
            outcome: OverlayOutcome::Canceled,
        });

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_w.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP,
            vx,
            vy,
            vw,
            vh,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return OverlayOutcome::Failed(i18n::capture_err_overlay_window(locale).to_string());
        }

        SetWindowLongPtrW(
            hwnd,
            GWLP_USERDATA,
            (&mut *state as *mut OverlayWindowState) as isize,
        );

        // Explicitly span the full multi-monitor virtual screen (including negative secondary origins).
        SetWindowPos(hwnd, HWND_TOPMOST, vx, vy, vw, vh, SWP_SHOWWINDOW);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetCursor(cursor);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        state.outcome
    }
}

fn extract_masked_channel(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let shifted_mask = mask >> shift;
    let raw = (pixel & mask) >> shift;
    if shifted_mask == 0xFF {
        raw as u8
    } else {
        ((u64::from(raw) * 255 + u64::from(shifted_mask / 2)) / u64::from(shifted_mask)) as u8
    }
}

/// Pure, unit-testable Win32 `CF_DIB` / `CF_DIBV5` decoder producing top-down straight RGBA (`width, height, Vec<u8>`).
#[cfg_attr(not(test), allow(dead_code))]
pub fn decode_dib_to_rgba(dib_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    decode_dib_to_rgba_locale(dib_bytes, UiLocale::Ja)
}

pub fn decode_dib_to_rgba_locale(
    dib_bytes: &[u8],
    locale: UiLocale,
) -> Result<(u32, u32, Vec<u8>), String> {
    if dib_bytes.len() < 40 {
        return Err(i18n::capture_err_dib_header_too_short(locale).to_string());
    }

    let bi_size = u32::from_le_bytes(dib_bytes[0..4].try_into().unwrap()) as usize;
    if bi_size < 40 || bi_size > dib_bytes.len() {
        return Err(i18n::format_capture_err_dib_invalid_header_size(
            bi_size, locale,
        ));
    }

    let bi_width = i32::from_le_bytes(dib_bytes[4..8].try_into().unwrap());
    let bi_height = i32::from_le_bytes(dib_bytes[8..12].try_into().unwrap());
    let bi_planes = u16::from_le_bytes(dib_bytes[12..14].try_into().unwrap());
    let bi_bit_count = u16::from_le_bytes(dib_bytes[14..16].try_into().unwrap());
    let bi_compression = u32::from_le_bytes(dib_bytes[16..20].try_into().unwrap());
    let bi_clr_used = u32::from_le_bytes(dib_bytes[32..36].try_into().unwrap()) as usize;

    if !(1..=16_384).contains(&bi_width)
        || bi_height == 0
        || bi_height == i32::MIN
        || bi_planes != 1
    {
        return Err(i18n::capture_err_dib_dimensions_unsupported(locale).to_string());
    }

    let top_down = bi_height < 0;
    let height_u32 = bi_height.unsigned_abs();
    if !(1..=16_384).contains(&height_u32) {
        return Err(i18n::capture_err_dib_height_unsupported(locale).to_string());
    }

    let width = bi_width as usize;
    let height = height_u32 as usize;

    match (bi_bit_count, bi_compression) {
        (24, c) if c == BI_RGB => {
            let stride = (width * 3 + 3) & !3;
            let pixel_offset = bi_size
                .checked_add(bi_clr_used.saturating_mul(4))
                .ok_or_else(|| i18n::capture_err_dib_offset_overflow(locale).to_string())?;
            let needed = pixel_offset
                .checked_add(stride.saturating_mul(height))
                .ok_or_else(|| i18n::capture_err_dib_buffer_len_overflow(locale).to_string())?;
            if dib_bytes.len() < needed {
                return Err(i18n::capture_err_dib_24bit_truncated(locale).to_string());
            }

            let mut out = vec![0u8; width * height * 4];
            for dst_y in 0..height {
                let src_y = if top_down { dst_y } else { height - 1 - dst_y };
                let row_base = pixel_offset + src_y * stride;
                for x in 0..width {
                    let s = row_base + x * 3;
                    let d = (dst_y * width + x) * 4;
                    out[d] = dib_bytes[s + 2]; // R
                    out[d + 1] = dib_bytes[s + 1]; // G
                    out[d + 2] = dib_bytes[s]; // B
                    out[d + 3] = 255;
                }
            }
            Ok((bi_width as u32, height_u32, out))
        }

        (32, c) if c == BI_RGB || c == BI_BITFIELDS => {
            let stride = width * 4;
            let raw_px_bytes = stride
                .checked_mul(height)
                .ok_or_else(|| i18n::capture_err_dib_pixel_size_too_large(locale).to_string())?;

            let (r_mask, g_mask, b_mask, a_mask, pixel_offset) = if c == BI_BITFIELDS {
                if dib_bytes.len() < 52 {
                    return Err(
                        i18n::capture_err_dib_32bit_bitfields_missing(locale).to_string(),
                    );
                }
                let rm = u32::from_le_bytes(dib_bytes[40..44].try_into().unwrap());
                let gm = u32::from_le_bytes(dib_bytes[44..48].try_into().unwrap());
                let bm = u32::from_le_bytes(dib_bytes[48..52].try_into().unwrap());
                let am = if bi_size >= 56 {
                    u32::from_le_bytes(dib_bytes[52..56].try_into().unwrap())
                } else {
                    0
                };
                let base_off = if bi_size == 40 {
                    52 + bi_clr_used * 4
                } else if dib_bytes.len() >= bi_size + 12 + raw_px_bytes
                    && dib_bytes.len() < bi_size + 16 + raw_px_bytes
                {
                    bi_size + 12
                } else {
                    bi_size + bi_clr_used * 4
                };
                (rm, gm, bm, am, base_off)
            } else {
                (
                    0x00FF_0000,
                    0x0000_FF00,
                    0x0000_00FF,
                    0xFF00_0000,
                    bi_size + bi_clr_used * 4,
                )
            };

            if dib_bytes.len() < pixel_offset + raw_px_bytes {
                return Err(i18n::capture_err_dib_32bit_truncated(locale).to_string());
            }

            let mut out = vec![0u8; width * height * 4];
            let mut any_nonzero_alpha = false;

            for dst_y in 0..height {
                let src_y = if top_down { dst_y } else { height - 1 - dst_y };
                let row_base = pixel_offset + src_y * stride;
                for x in 0..width {
                    let s = row_base + x * 4;
                    let px = u32::from_le_bytes(dib_bytes[s..s + 4].try_into().unwrap());
                    let r = extract_masked_channel(px, r_mask);
                    let g = extract_masked_channel(px, g_mask);
                    let b = extract_masked_channel(px, b_mask);
                    let a = if a_mask != 0 {
                        extract_masked_channel(px, a_mask)
                    } else {
                        0
                    };
                    if a != 0 {
                        any_nonzero_alpha = true;
                    }
                    let d = (dst_y * width + x) * 4;
                    out[d] = r;
                    out[d + 1] = g;
                    out[d + 2] = b;
                    out[d + 3] = a;
                }
            }

            // Win32 GDI `BGRX` 32-bit DIBs frequently store `0` in all alpha bytes.
            if !any_nonzero_alpha {
                for px in out.as_chunks_mut::<4>().0.iter_mut() {
                    px[3] = 255;
                }
            }

            Ok((bi_width as u32, height_u32, out))
        }

        _ => Err(i18n::format_capture_err_dib_unsupported_format(
            bi_bit_count,
            bi_compression,
            locale,
        )),
    }
}

struct ClipboardOpenGuard;

impl Drop for ClipboardOpenGuard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

struct GlobalLockGuard(HGLOBAL);

impl Drop for GlobalLockGuard {
    fn drop(&mut self) {
        unsafe {
            GlobalUnlock(self.0);
        }
    }
}

unsafe fn copy_clipboard_hglobal_bytes(format: u32) -> Option<Vec<u8>> {
    let handle: HANDLE = unsafe { GetClipboardData(format) };
    if handle.is_null() {
        return None;
    }
    let hglobal: HGLOBAL = handle;
    let size = unsafe { GlobalSize(hglobal) };
    if size == 0 {
        return None;
    }
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return None;
    }
    let _lock_guard = GlobalLockGuard(hglobal);
    let slice = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), size) };
    Some(slice.to_vec())
}

/// Reads an image from the Windows clipboard (`"PNG"`, `"image/png"`, `CF_DIBV5`, or `CF_DIB`) ONLY when
/// `CF_UNICODETEXT` is NOT present (returning `Ok(None)` whenever text is on the clipboard).
#[allow(dead_code)]
pub fn read_clipboard_image_rgba() -> Result<Option<(u32, u32, Vec<u8>)>, String> {
    read_clipboard_image_rgba_locale(UiLocale::Ja)
}

pub fn read_clipboard_image_rgba_locale(
    locale: UiLocale,
) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
    // SAFETY: Queries Win32 clipboard format availability and copies `HGLOBAL` bytes under RAII guards.
    unsafe {
        if IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT)) != 0 {
            return Ok(None);
        }

        let png_w = encode_utf16_null("PNG");
        let mime_png_w = encode_utf16_null("image/png");
        let fmt_png = RegisterClipboardFormatW(png_w.as_ptr());
        let fmt_mime_png = RegisterClipboardFormatW(mime_png_w.as_ptr());

        let has_png = fmt_png != 0 && IsClipboardFormatAvailable(fmt_png) != 0;
        let has_mime_png = fmt_mime_png != 0 && IsClipboardFormatAvailable(fmt_mime_png) != 0;
        let has_dibv5 = IsClipboardFormatAvailable(u32::from(CF_DIBV5)) != 0;
        let has_dib = IsClipboardFormatAvailable(u32::from(CF_DIB)) != 0;

        if !has_png && !has_mime_png && !has_dibv5 && !has_dib {
            return Ok(None);
        }

        let mut opened: BOOL = 0;
        for attempt in 0..3 {
            opened = OpenClipboard(null_mut());
            if opened != 0 {
                break;
            }
            if attempt < 2 {
                thread::sleep(Duration::from_millis(10));
            }
        }
        if opened == 0 {
            return Err(i18n::capture_err_clipboard_busy(locale).to_string());
        }
        let _clip_guard = ClipboardOpenGuard;

        // Re-verify inside lock that text didn't arrive concurrently
        if IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT)) != 0 {
            return Ok(None);
        }

        for png_format in [fmt_png, fmt_mime_png] {
            if png_format != 0
                && IsClipboardFormatAvailable(png_format) != 0
                && let Some(raw_png) = copy_clipboard_hglobal_bytes(png_format)
            {
                let decoded =
                    image::load_from_memory_with_format(&raw_png, image::ImageFormat::Png)
                        .map_err(|e| i18n::format_capture_err_clipboard_png_decode(&e, locale))?
                        .into_rgba8();
                let (w, h) = decoded.dimensions();
                return Ok(Some((w, h, decoded.into_raw())));
            }
        }

        for dib_format in [u32::from(CF_DIBV5), u32::from(CF_DIB)] {
            if IsClipboardFormatAvailable(dib_format) != 0
                && let Some(raw_dib) = copy_clipboard_hglobal_bytes(dib_format)
            {
                let (w, h, rgba) = decode_dib_to_rgba_locale(&raw_dib, locale)?;
                return Ok(Some((w, h, rgba)));
            }
        }

        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_le_u16(buf: &mut Vec<u8>, v: u16) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn push_le_u32(buf: &mut Vec<u8>, v: u32) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn push_le_i32(buf: &mut Vec<u8>, v: i32) {
        buf.extend_from_slice(&v.to_le_bytes());
    }

    #[test]
    fn dib_decoder_handles_24bit_padded_bottom_up_and_32bit_bgrx_zero_alpha() {
        // (a) Odd-width (3 x 2) 24-bit bottom-up BGR DIB with 4-byte row padding (stride = 12 bytes/row)
        let mut dib24 = Vec::new();
        push_le_u32(&mut dib24, 40); // biSize
        push_le_i32(&mut dib24, 3); // biWidth = 3
        push_le_i32(&mut dib24, 2); // biHeight = +2 (bottom-up)
        push_le_u16(&mut dib24, 1); // biPlanes = 1
        push_le_u16(&mut dib24, 24); // biBitCount = 24
        push_le_u32(&mut dib24, BI_RGB); // biCompression = BI_RGB
        push_le_u32(&mut dib24, 24); // biSizeImage
        push_le_i32(&mut dib24, 0);
        push_le_i32(&mut dib24, 0);
        push_le_u32(&mut dib24, 0);
        push_le_u32(&mut dib24, 0);

        // Bottom row (y_top = 1): 3 BGR pixels + 3 padding bytes = 12 bytes
        dib24.extend_from_slice(&[
            10, 20, 30, // (x=0, y=1) -> RGB(30, 20, 10)
            40, 50, 60, // (x=1, y=1) -> RGB(60, 50, 40)
            70, 80, 90, // (x=2, y=1) -> RGB(90, 80, 70)
            0xAA, 0xBB, 0xCC, // 3-byte stride alignment padding
        ]);
        // Top row (y_top = 0): 3 BGR pixels + 3 padding bytes = 12 bytes
        dib24.extend_from_slice(&[
            1, 2, 3, // (x=0, y=0) -> RGB(3, 2, 1)
            4, 5, 6, // (x=1, y=0) -> RGB(6, 5, 4)
            7, 8, 9, // (x=2, y=0) -> RGB(9, 8, 7)
            0xDD, 0xEE, 0xFF, // padding
        ]);

        let (w24, h24, rgba24) = decode_dib_to_rgba(&dib24).unwrap();
        assert_eq!((w24, h24), (3, 2));
        assert_eq!(
            rgba24,
            vec![
                // Top row (y = 0)
                3, 2, 1, 255, 6, 5, 4, 255, 9, 8, 7, 255, // Bottom row (y = 1)
                30, 20, 10, 255, 60, 50, 40, 255, 90, 80, 70, 255,
            ]
        );

        // (b) 2 x 2 32-bit bottom-up BGRX DIB with X (alpha) == 0 everywhere
        let mut dib32 = Vec::new();
        push_le_u32(&mut dib32, 40);
        push_le_i32(&mut dib32, 2); // biWidth = 2
        push_le_i32(&mut dib32, 2); // biHeight = +2 (bottom-up)
        push_le_u16(&mut dib32, 1);
        push_le_u16(&mut dib32, 32);
        push_le_u32(&mut dib32, BI_RGB);
        push_le_u32(&mut dib32, 16);
        push_le_i32(&mut dib32, 0);
        push_le_i32(&mut dib32, 0);
        push_le_u32(&mut dib32, 0);
        push_le_u32(&mut dib32, 0);

        // Bottom row (y = 1): BGRX with X=0
        dib32.extend_from_slice(&[100, 110, 120, 0, 130, 140, 150, 0]);
        // Top row (y = 0): BGRX with X=0
        dib32.extend_from_slice(&[11, 22, 33, 0, 44, 55, 66, 0]);

        let (w32, h32, rgba32) = decode_dib_to_rgba(&dib32).unwrap();
        assert_eq!((w32, h32), (2, 2));
        assert_eq!(
            rgba32,
            vec![
                33, 22, 11, 255, 66, 55, 44, 255, 120, 110, 100, 255, 150, 140, 130, 255,
            ]
        );
    }
}
