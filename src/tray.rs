use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError, HANDLE,
    HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, ReleaseDC,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, AppendMenuW, CW_USEDEFAULT, CreateIconIndirect,
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowW, GWLP_USERDATA, GetCursorPos, GetMessageW, GetWindowLongPtrW,
    HICON, HWND_NOTOPMOST, HWND_TOPMOST, ICONINFO, IsIconic, IsWindowVisible, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
    WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW, WS_OVERLAPPED,
};

use crate::capture::CaptureController;
use crate::config::{AppConfig, HotkeyBinding};
use crate::icons::{generate_app_icon_rgba, generate_countdown_icon_rgba};

const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\AzureTranslatorTool_SingleInstance_v1";
const HELPER_WINDOW_CLASS_NAME: &str = "AzureTranslatorToolTrayHelper_v1";
const HELPER_WINDOW_TITLE: &str = "AzureTranslatorToolTrayHelper";
const WAKE_EXISTING_MESSAGE_NAME: &str = "AzureTranslatorTool_WakeExisting_v1";
const TASKBAR_CREATED_MESSAGE_NAME: &str = "TaskbarCreated";
const TRAY_TOOLTIP: &str = "Azure Translator Tool";

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_SYNC_HOTKEYS: u32 = WM_APP + 2;
const WM_SHUTDOWN_HELPER: u32 = WM_APP + 3;
pub const WM_UPDATE_TRAY_COUNTDOWN: u32 = WM_APP + 4;

const TRAY_ICON_UID: u32 = 1;
const HOTKEY_ID_TOGGLE_WINDOW: i32 = 1;
const HOTKEY_ID_OCR_CAPTURE: i32 = 2;

const ID_TRAY_TOGGLE_VIS: usize = 1001;
const ID_TRAY_OCR_NOW: usize = 1002;
const ID_TRAY_OCR_DELAY: usize = 1003;
const ID_TRAY_ALWAYS_ON_TOP: usize = 1004;
const ID_TRAY_SETTINGS: usize = 1005;
const ID_TRAY_EXIT: usize = 1006;
const ID_TRAY_CANCEL_COUNTDOWN: usize = 1007;

fn encode_utf16_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn hwnd_from_raw(raw: isize) -> HWND {
    raw as HWND
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrTriggerSource {
    TrayMenu,
    GlobalHotkey,
    InputPaneButton,
}

impl OcrTriggerSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::TrayMenu => "トレイメニュー",
            Self::GlobalHotkey => "ホットキー",
            Self::InputPaneButton => "入力ペインOCRボタン",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum HotkeyRegStatus {
    #[default]
    Disabled,
    Registered,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySharedSnapshot {
    pub ocr_delay_secs: u32,
    pub always_on_top: bool,
    pub close_to_tray: bool,
    pub toggle_window_hotkey: HotkeyBinding,
    pub ocr_capture_hotkey: HotkeyBinding,
}

impl TraySharedSnapshot {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            ocr_delay_secs: cfg.ocr_delay_secs,
            always_on_top: cfg.always_on_top,
            close_to_tray: cfg.close_to_tray,
            toggle_window_hotkey: cfg.toggle_window_hotkey.clone(),
            ocr_capture_hotkey: cfg.ocr_capture_hotkey.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    ShowAndFocusWindow,
    HideWindowToTray,
    OpenSettings,
    SetAlwaysOnTop(bool),
    HotkeyStatusUpdated {
        toggle_status: HotkeyRegStatus,
        ocr_status: HotkeyRegStatus,
    },
    ExitRequested,
}

pub struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is a valid mutex handle returned by `CreateMutexW`.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

/// Acquires the named single-instance Win32 mutex, or wakes the existing resident instance and returns `None`.
pub fn acquire_single_instance_or_wake_existing() -> Option<SingleInstanceGuard> {
    let mutex_w = encode_utf16_null(SINGLE_INSTANCE_MUTEX_NAME);
    // SAFETY: `mutex_w` is null-terminated UTF-16 valid for the call duration.
    let handle = unsafe { CreateMutexW(null(), 0, mutex_w.as_ptr()) };
    // SAFETY: Queries thread-local Win32 error immediately after `CreateMutexW`.
    let err = unsafe { GetLastError() };

    if err == ERROR_ALREADY_EXISTS {
        if !handle.is_null() {
            // SAFETY: Closes duplicate mutex handle before waking primary process.
            unsafe {
                CloseHandle(handle);
            }
        }

        // SAFETY: Grants foreground activation permission and posts wake message to existing helper window.
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
            let wake_w = encode_utf16_null(WAKE_EXISTING_MESSAGE_NAME);
            let wake_msg = RegisterWindowMessageW(wake_w.as_ptr());
            let class_w = encode_utf16_null(HELPER_WINDOW_CLASS_NAME);

            for attempt in 0..3 {
                let existing_hwnd = FindWindowW(class_w.as_ptr(), null());
                if !existing_hwnd.is_null() {
                    if wake_msg != 0 {
                        PostMessageW(existing_hwnd, wake_msg, 0, 0);
                    }
                    break;
                }
                if attempt < 2 {
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
        return None;
    }

    Some(SingleInstanceGuard(handle))
}

pub struct TrayHandle {
    main_hwnd_raw: isize,
    shared: Arc<Mutex<TraySharedSnapshot>>,
    capture_ctrl: Arc<Mutex<Option<Arc<CaptureController>>>>,
    exit_requested: Arc<AtomicBool>,
    helper_hwnd: Arc<AtomicIsize>,
    evt_rx: Receiver<TrayEvent>,
    join_handle: Option<JoinHandle<()>>,
    shutdown_sent: bool,
}

impl TrayHandle {
    pub fn spawn(
        main_hwnd_raw: isize,
        egui_ctx: egui::Context,
        initial_snapshot: TraySharedSnapshot,
    ) -> Self {
        let shared = Arc::new(Mutex::new(initial_snapshot));
        let capture_ctrl = Arc::new(Mutex::new(None));
        let exit_requested = Arc::new(AtomicBool::new(false));
        let helper_hwnd = Arc::new(AtomicIsize::new(0));
        let (evt_tx, evt_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<isize>(1);

        let shared_bg = Arc::clone(&shared);
        let capture_bg = Arc::clone(&capture_ctrl);
        let exit_bg = Arc::clone(&exit_requested);
        let helper_bg = Arc::clone(&helper_hwnd);

        let join_handle = thread::Builder::new()
            .name("win32-tray-hotkey".to_string())
            .spawn(move || {
                run_win32_tray_thread(
                    main_hwnd_raw,
                    egui_ctx,
                    shared_bg,
                    capture_bg,
                    exit_bg,
                    helper_bg,
                    evt_tx,
                    ready_tx,
                );
            })
            .ok();

        let _ = ready_rx.recv_timeout(Duration::from_millis(1500));

        Self {
            main_hwnd_raw,
            shared,
            capture_ctrl,
            exit_requested,
            helper_hwnd,
            evt_rx,
            join_handle,
            shutdown_sent: false,
        }
    }

    pub fn main_hwnd_raw(&self) -> isize {
        self.main_hwnd_raw
    }

    pub fn helper_hwnd_arc(&self) -> Arc<AtomicIsize> {
        Arc::clone(&self.helper_hwnd)
    }

    pub fn exit_requested_arc(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.exit_requested)
    }

    pub fn attach_capture_controller(&self, ctrl: Arc<CaptureController>) {
        let mut guard = self
            .capture_ctrl
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(ctrl);
    }

    pub fn try_recv(&self) -> Option<TrayEvent> {
        self.evt_rx.try_recv().ok()
    }

    pub fn is_exit_requested(&self) -> bool {
        self.exit_requested.load(Ordering::SeqCst)
    }

    pub fn mark_exit_requested(&self) {
        self.exit_requested.store(true, Ordering::SeqCst);
    }

    pub fn sync_config(&self, cfg: &AppConfig) {
        let next = TraySharedSnapshot::from_config(cfg);
        let hotkeys_changed = {
            let mut guard = self
                .shared
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let changed = guard.toggle_window_hotkey != next.toggle_window_hotkey
                || guard.ocr_capture_hotkey != next.ocr_capture_hotkey;
            *guard = next;
            changed
        };

        if hotkeys_changed {
            self.request_hotkey_resync();
        }
    }

    pub fn request_hotkey_resync(&self) {
        let raw = self.helper_hwnd.load(Ordering::SeqCst);
        if raw != 0 {
            // SAFETY: Posts custom message to our living helper window thread.
            unsafe {
                PostMessageW(hwnd_from_raw(raw), WM_SYNC_HOTKEYS, 0, 0);
            }
        }
    }

    pub fn shutdown(&mut self) {
        if self.shutdown_sent {
            return;
        }
        self.shutdown_sent = true;
        let raw = self.helper_hwnd.swap(0, Ordering::SeqCst);
        if raw != 0 {
            // SAFETY: Signals the helper window thread to delete tray icon, unregister hotkeys, and quit.
            unsafe {
                PostMessageW(hwnd_from_raw(raw), WM_SHUTDOWN_HELPER, 0, 0);
            }
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct HelperWindowState {
    main_hwnd: HWND,
    egui_ctx: egui::Context,
    shared: Arc<Mutex<TraySharedSnapshot>>,
    capture_ctrl: Arc<Mutex<Option<Arc<CaptureController>>>>,
    exit_requested: Arc<AtomicBool>,
    evt_tx: Sender<TrayEvent>,
    nid: NOTIFYICONDATAW,
    nid_added: bool,
    base_hicon: HICON,
    countdown_hicon: HICON,
    wake_msg_id: u32,
    taskbar_created_msg_id: u32,
    menu_open: bool,
}

fn set_nid_tooltip(nid: &mut NOTIFYICONDATAW, text: &str) {
    nid.szTip.fill(0);
    let tip_cap = nid.szTip.len() - 1;
    for (dst, ch) in nid.szTip.iter_mut().take(tip_cap).zip(text.encode_utf16()) {
        *dst = ch;
    }
}

/// Converts a 32x32 straight-RGBA pixel buffer into a Win32 32-bit BGRA `HICON`.
unsafe fn create_hicon_from_rgba(size: u32, rgba: &[u8]) -> HICON {
    let expected_len = (size as usize) * (size as usize) * 4;
    if size == 0 || rgba.len() != expected_len {
        return null_mut();
    }

    let mut bmi: BITMAPINFO = unsafe { zeroed() };
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size as i32;
    bmi.bmiHeader.biHeight = -(size as i32); // top-down DIB
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let hdc = unsafe { GetDC(null_mut()) };
    let mut bits_ptr: *mut c_void = null_mut();
    let hbm_color =
        unsafe { CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0) };
    unsafe {
        ReleaseDC(null_mut(), hdc);
    }

    if hbm_color.is_null() || bits_ptr.is_null() {
        if !hbm_color.is_null() {
            unsafe {
                DeleteObject(hbm_color);
            }
        }
        return null_mut();
    }

    let dst = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), expected_len) };
    for (src_px, dst_px) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        dst_px[0] = src_px[2]; // B
        dst_px[1] = src_px[1]; // G
        dst_px[2] = src_px[0]; // R
        dst_px[3] = src_px[3]; // A
    }

    // 1-bpp AND mask padded to 16-bit word boundaries per scanline
    let mask_stride = (size as usize).div_ceil(16) * 2;
    let mut mask_bits = vec![0u8; mask_stride * (size as usize)];
    for y in 0..(size as usize) {
        for x in 0..(size as usize) {
            let alpha = rgba[(y * (size as usize) + x) * 4 + 3];
            if alpha == 0 {
                mask_bits[y * mask_stride + (x / 8)] |= 0x80 >> (x % 8);
            }
        }
    }

    let hbm_mask = unsafe {
        CreateBitmap(
            size as i32,
            size as i32,
            1,
            1,
            mask_bits.as_ptr().cast::<c_void>(),
        )
    };
    if hbm_mask.is_null() {
        unsafe {
            DeleteObject(hbm_color);
        }
        return null_mut();
    }

    let icon_info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = unsafe { CreateIconIndirect(&icon_info) };

    unsafe {
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
    }

    hicon
}

/// CRITICAL INVARIANT: Never call `egui_ctx.request_repaint()` when `IsWindowVisible(main_hwnd) == 0`,
/// because `eframe 0.31.1` + `winit 0.30.13` sets `ControlFlow::Poll` and waits for `WM_PAINT`, which
/// Win32 never synthesizes on hidden (`SW_HIDE`) windows.
unsafe fn request_repaint_if_main_visible(main_hwnd: HWND, egui_ctx: &egui::Context) {
    if !main_hwnd.is_null() && unsafe { IsWindowVisible(main_hwnd) } != 0 {
        egui_ctx.request_repaint();
    }
}

/// Makes `main_hwnd` visible and foregrounded directly via Win32 BEFORE `egui_ctx.request_repaint()` is called.
unsafe fn safe_wake_main_window(main_hwnd: HWND) {
    if !main_hwnd.is_null() {
        let show_cmd = if unsafe { IsIconic(main_hwnd) } != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        unsafe {
            ShowWindow(main_hwnd, show_cmd);
            SetForegroundWindow(main_hwnd);
        }
    }
}

unsafe fn is_main_window_visible_on_screen(main_hwnd: HWND) -> bool {
    !main_hwnd.is_null()
        && unsafe { IsWindowVisible(main_hwnd) } != 0
        && unsafe { IsIconic(main_hwnd) } == 0
}

fn hotkey_modifiers_to_win32(binding: &HotkeyBinding) -> HOT_KEY_MODIFIERS {
    let mut mods: HOT_KEY_MODIFIERS = MOD_NOREPEAT;
    if binding.ctrl {
        mods |= MOD_CONTROL;
    }
    if binding.alt {
        mods |= MOD_ALT;
    }
    if binding.shift {
        mods |= MOD_SHIFT;
    }
    if binding.win {
        mods |= MOD_WIN;
    }
    mods
}

unsafe fn register_single_hotkey(
    helper_hwnd: HWND,
    id: i32,
    binding: &HotkeyBinding,
) -> HotkeyRegStatus {
    if !binding.enabled || !binding.is_valid_combo() {
        return HotkeyRegStatus::Disabled;
    }
    let Some(vk) = binding.vk else {
        return HotkeyRegStatus::Disabled;
    };
    let mods = hotkey_modifiers_to_win32(binding);
    let ok = unsafe { RegisterHotKey(helper_hwnd, id, mods, vk) };
    if ok != 0 {
        HotkeyRegStatus::Registered
    } else {
        let err = unsafe { GetLastError() };
        if err == ERROR_HOTKEY_ALREADY_REGISTERED {
            HotkeyRegStatus::Failed("他アプリで使用中のため登録不可".to_string())
        } else {
            HotkeyRegStatus::Failed(format!("登録失敗 (Win32 error {err})"))
        }
    }
}

unsafe fn sync_all_hotkeys(helper_hwnd: HWND, state: &HelperWindowState) {
    unsafe {
        UnregisterHotKey(helper_hwnd, HOTKEY_ID_TOGGLE_WINDOW);
        UnregisterHotKey(helper_hwnd, HOTKEY_ID_OCR_CAPTURE);
    }

    let (toggle_binding, ocr_binding) = {
        let guard = state
            .shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            guard.toggle_window_hotkey.clone(),
            guard.ocr_capture_hotkey.clone(),
        )
    };

    let toggle_status =
        unsafe { register_single_hotkey(helper_hwnd, HOTKEY_ID_TOGGLE_WINDOW, &toggle_binding) };
    let ocr_status =
        if toggle_binding.enabled && ocr_binding.enabled && toggle_binding.same_combo(&ocr_binding)
        {
            HotkeyRegStatus::Failed("表示切替ホットキーと重複しています".to_string())
        } else {
            unsafe { register_single_hotkey(helper_hwnd, HOTKEY_ID_OCR_CAPTURE, &ocr_binding) }
        };

    let _ = state.evt_tx.send(TrayEvent::HotkeyStatusUpdated {
        toggle_status,
        ocr_status,
    });
    unsafe {
        request_repaint_if_main_visible(state.main_hwnd, &state.egui_ctx);
    }
}

unsafe fn toggle_main_window_visibility(state: &HelperWindowState) {
    if unsafe { is_main_window_visible_on_screen(state.main_hwnd) } {
        let _ = state.evt_tx.send(TrayEvent::HideWindowToTray);
        unsafe {
            request_repaint_if_main_visible(state.main_hwnd, &state.egui_ctx);
        }
    } else {
        unsafe {
            safe_wake_main_window(state.main_hwnd);
        }
        let _ = state.evt_tx.send(TrayEvent::ShowAndFocusWindow);
        unsafe {
            request_repaint_if_main_visible(state.main_hwnd, &state.egui_ctx);
        }
    }
}

unsafe fn show_tray_context_menu(helper_hwnd: HWND, state: &mut HelperWindowState) {
    if state.menu_open {
        return;
    }
    state.menu_open = true;

    let snap = state
        .shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let ctrl_opt = state
        .capture_ctrl
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let active_countdown = ctrl_opt.as_ref().map_or(0, |c| c.active_countdown_secs());
    let visible_on_screen = unsafe { is_main_window_visible_on_screen(state.main_hwnd) };

    let hmenu = unsafe { CreatePopupMenu() };
    if hmenu.is_null() {
        state.menu_open = false;
        return;
    }

    let toggle_label = if visible_on_screen {
        encode_utf16_null("トレイに格納")
    } else {
        encode_utf16_null("ウィンドウを表示")
    };
    let cancel_countdown_label = (active_countdown > 0)
        .then(|| encode_utf16_null(&format!("切り取り待機を中止 (残り {active_countdown}秒)")));
    let ocr_now_label = encode_utf16_null("切り取り");
    let ocr_delay_label = encode_utf16_null(&format!("{}秒後切り取り", snap.ocr_delay_secs));
    let aot_label = encode_utf16_null("最前面固定");
    let settings_label = encode_utf16_null("設定...");
    let exit_label = encode_utf16_null("終了");

    unsafe {
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_TOGGLE_VIS, toggle_label.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        if let Some(cancel_label) = &cancel_countdown_label {
            AppendMenuW(
                hmenu,
                MF_STRING,
                ID_TRAY_CANCEL_COUNTDOWN,
                cancel_label.as_ptr(),
            );
            AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        }
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_OCR_NOW, ocr_now_label.as_ptr());
        AppendMenuW(
            hmenu,
            MF_STRING,
            ID_TRAY_OCR_DELAY,
            ocr_delay_label.as_ptr(),
        );
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        let aot_flags = MF_STRING
            | if snap.always_on_top {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
        AppendMenuW(hmenu, aot_flags, ID_TRAY_ALWAYS_ON_TOP, aot_label.as_ptr());
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_SETTINGS, settings_label.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_EXIT, exit_label.as_ptr());
    }

    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut pt);
        SetForegroundWindow(helper_hwnd);
    }
    let cmd = unsafe {
        TrackPopupMenu(
            hmenu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            helper_hwnd,
            null(),
        )
    } as usize;
    unsafe {
        PostMessageW(helper_hwnd, WM_NULL, 0, 0);
        DestroyMenu(hmenu);
    }

    state.menu_open = false;

    match cmd {
        ID_TRAY_TOGGLE_VIS => unsafe {
            toggle_main_window_visibility(state);
        },
        ID_TRAY_CANCEL_COUNTDOWN => {
            if let Some(ctrl) = &ctrl_opt {
                ctrl.cancel_countdown();
            }
        }
        ID_TRAY_OCR_NOW => {
            // CRITICAL: Do NOT wake `main_hwnd` before capture so hidden-tray capture neither
            // obscures the target screen nor spins `winit` if the user cancels.
            if let Some(ctrl) = &ctrl_opt {
                ctrl.trigger_capture(0, OcrTriggerSource::TrayMenu);
            }
        }
        ID_TRAY_OCR_DELAY => {
            if let Some(ctrl) = &ctrl_opt {
                ctrl.trigger_capture(snap.ocr_delay_secs, OcrTriggerSource::TrayMenu);
            }
        }
        ID_TRAY_ALWAYS_ON_TOP => {
            let next = !snap.always_on_top;
            {
                let mut guard = state
                    .shared
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                guard.always_on_top = next;
            }
            if !state.main_hwnd.is_null() {
                unsafe {
                    SetWindowPos(
                        state.main_hwnd,
                        if next { HWND_TOPMOST } else { HWND_NOTOPMOST },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            let _ = state.evt_tx.send(TrayEvent::SetAlwaysOnTop(next));
            unsafe {
                request_repaint_if_main_visible(state.main_hwnd, &state.egui_ctx);
            }
        }
        ID_TRAY_SETTINGS => {
            unsafe {
                safe_wake_main_window(state.main_hwnd);
            }
            let _ = state.evt_tx.send(TrayEvent::OpenSettings);
            unsafe {
                request_repaint_if_main_visible(state.main_hwnd, &state.egui_ctx);
            }
        }
        ID_TRAY_EXIT => {
            state.exit_requested.store(true, Ordering::SeqCst);
            let _ = state.evt_tx.send(TrayEvent::ExitRequested);
            if !state.main_hwnd.is_null() {
                unsafe {
                    if IsWindowVisible(state.main_hwnd) == 0 {
                        ShowWindow(state.main_hwnd, SW_SHOWNOACTIVATE);
                    }
                    PostMessageW(state.main_hwnd, WM_CLOSE, 0, 0);
                    request_repaint_if_main_visible(state.main_hwnd, &state.egui_ctx);
                }
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn helper_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut HelperWindowState;
    if state_ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &mut *state_ptr };

    match msg {
        WM_TRAY_CALLBACK => {
            let mouse_msg = (lparam as u32) & 0xFFFF;
            match mouse_msg {
                WM_LBUTTONUP => unsafe {
                    toggle_main_window_visibility(state);
                },
                WM_RBUTTONUP | WM_CONTEXTMENU => unsafe {
                    show_tray_context_menu(hwnd, state);
                },
                _ => {}
            }
            0
        }
        WM_SYNC_HOTKEYS => {
            unsafe {
                sync_all_hotkeys(hwnd, state);
            }
            0
        }
        WM_HOTKEY => {
            let hotkey_id = wparam as i32;
            match hotkey_id {
                HOTKEY_ID_TOGGLE_WINDOW => unsafe {
                    toggle_main_window_visibility(state);
                },
                HOTKEY_ID_OCR_CAPTURE => {
                    // Capture desktop BEFORE waking a hidden window!
                    let ctrl_opt = state
                        .capture_ctrl
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .clone();
                    if let Some(ctrl) = ctrl_opt {
                        ctrl.trigger_capture(0, OcrTriggerSource::GlobalHotkey);
                    }
                }
                _ => {}
            }
            0
        }
        WM_UPDATE_TRAY_COUNTDOWN => {
            let remaining_secs = (wparam as u32).min(99);
            if remaining_secs > 0 {
                let rgba = generate_countdown_icon_rgba(32, remaining_secs);
                let new_hicon = unsafe { create_hicon_from_rgba(32, &rgba) };
                if !new_hicon.is_null() {
                    let prev_countdown = state.countdown_hicon;
                    state.countdown_hicon = new_hicon;
                    state.nid.hIcon = new_hicon;
                    set_nid_tooltip(
                        &mut state.nid,
                        &format!("{TRAY_TOOLTIP} — {remaining_secs}秒後に切り取り (Escで中止)"),
                    );
                    if state.nid_added {
                        unsafe {
                            Shell_NotifyIconW(NIM_MODIFY, &state.nid);
                        }
                    }
                    if !prev_countdown.is_null() {
                        unsafe {
                            DestroyIcon(prev_countdown);
                        }
                    }
                }
            } else {
                let prev_countdown = state.countdown_hicon;
                state.countdown_hicon = null_mut();
                state.nid.hIcon = state.base_hicon;
                set_nid_tooltip(&mut state.nid, TRAY_TOOLTIP);
                if state.nid_added {
                    unsafe {
                        Shell_NotifyIconW(NIM_MODIFY, &state.nid);
                    }
                }
                if !prev_countdown.is_null() {
                    unsafe {
                        DestroyIcon(prev_countdown);
                    }
                }
            }
            0
        }
        WM_SHUTDOWN_HELPER => {
            unsafe {
                UnregisterHotKey(hwnd, HOTKEY_ID_TOGGLE_WINDOW);
                UnregisterHotKey(hwnd, HOTKEY_ID_OCR_CAPTURE);
                if state.nid_added {
                    Shell_NotifyIconW(NIM_DELETE, &state.nid);
                    state.nid_added = false;
                }
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => {
            if state.wake_msg_id != 0 && msg == state.wake_msg_id {
                unsafe {
                    safe_wake_main_window(state.main_hwnd);
                }
                let _ = state.evt_tx.send(TrayEvent::ShowAndFocusWindow);
                unsafe {
                    request_repaint_if_main_visible(state.main_hwnd, &state.egui_ctx);
                }
                0
            } else if state.taskbar_created_msg_id != 0 && msg == state.taskbar_created_msg_id {
                unsafe {
                    state.nid_added = Shell_NotifyIconW(NIM_ADD, &state.nid) != 0;
                }
                0
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_win32_tray_thread(
    main_hwnd_raw: isize,
    egui_ctx: egui::Context,
    shared: Arc<Mutex<TraySharedSnapshot>>,
    capture_ctrl: Arc<Mutex<Option<Arc<CaptureController>>>>,
    exit_requested: Arc<AtomicBool>,
    helper_hwnd_out: Arc<AtomicIsize>,
    evt_tx: Sender<TrayEvent>,
    ready_tx: mpsc::SyncSender<isize>,
) {
    let class_w = encode_utf16_null(HELPER_WINDOW_CLASS_NAME);
    let title_w = encode_utf16_null(HELPER_WINDOW_TITLE);
    let wake_w = encode_utf16_null(WAKE_EXISTING_MESSAGE_NAME);
    let taskbar_w = encode_utf16_null(TASKBAR_CREATED_MESSAGE_NAME);

    // SAFETY: Standard Win32 window class registration and hidden top-level helper window creation.
    unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(helper_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_w.as_ptr(),
            hIconSm: null_mut(),
        };
        let _ = RegisterClassExW(&wc);

        // Hidden top-level window (`hwndparent = null_mut()`, NOT `HWND_MESSAGE`) so it receives
        // top-level `"TaskbarCreated"` broadcasts if Windows `explorer.exe` restarts.
        let helper_hwnd = CreateWindowExW(
            0,
            class_w.as_ptr(),
            title_w.as_ptr(),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if helper_hwnd.is_null() {
            let _ = ready_tx.send(0);
            return;
        }

        let wake_msg_id = RegisterWindowMessageW(wake_w.as_ptr());
        let taskbar_created_msg_id = RegisterWindowMessageW(taskbar_w.as_ptr());

        let rgba = generate_app_icon_rgba(32);
        let hicon = create_hicon_from_rgba(32, &rgba);

        let mut nid: NOTIFYICONDATAW = zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = helper_hwnd;
        nid.uID = TRAY_ICON_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = hicon;
        set_nid_tooltip(&mut nid, TRAY_TOOLTIP);

        let nid_added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;

        let mut state = Box::new(HelperWindowState {
            main_hwnd: hwnd_from_raw(main_hwnd_raw),
            egui_ctx,
            shared,
            capture_ctrl,
            exit_requested,
            evt_tx,
            nid,
            nid_added,
            base_hicon: hicon,
            countdown_hicon: null_mut(),
            wake_msg_id,
            taskbar_created_msg_id,
            menu_open: false,
        });

        SetWindowLongPtrW(
            helper_hwnd,
            GWLP_USERDATA,
            (&mut *state as *mut HelperWindowState) as isize,
        );

        sync_all_hotkeys(helper_hwnd, &state);

        let raw_helper = helper_hwnd as isize;
        helper_hwnd_out.store(raw_helper, Ordering::SeqCst);
        let _ = ready_tx.send(raw_helper);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        helper_hwnd_out.store(0, Ordering::SeqCst);
        SetWindowLongPtrW(helper_hwnd, GWLP_USERDATA, 0);
        if state.nid_added {
            Shell_NotifyIconW(NIM_DELETE, &state.nid);
            state.nid_added = false;
        }
        if !state.countdown_hicon.is_null() {
            DestroyIcon(state.countdown_hicon);
            state.countdown_hicon = null_mut();
        }
        if !state.base_hicon.is_null() {
            DestroyIcon(state.base_hicon);
            state.base_hicon = null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hicon_creation_from_procedural_rgba_succeeds_and_cleans_up() {
        let rgba = generate_app_icon_rgba(32);
        // SAFETY: Creates and immediately destroys an in-memory GDI HICON without touching the tray.
        unsafe {
            let hicon = create_hicon_from_rgba(32, &rgba);
            assert!(
                !hicon.is_null(),
                "Expected valid Win32 HICON from 32x32 RGBA"
            );
            assert_ne!(DestroyIcon(hicon), 0);

            let invalid = create_hicon_from_rgba(32, &[0u8; 16]);
            assert!(invalid.is_null());
        }
    }

    #[test]
    fn hotkey_modifier_bitflags_always_include_norepeat() {
        let binding = HotkeyBinding {
            enabled: true,
            ctrl: true,
            alt: true,
            shift: true,
            win: false,
            vk: Some(0x53),
        };
        let mods = hotkey_modifiers_to_win32(&binding);
        assert_eq!(mods, MOD_NOREPEAT | MOD_CONTROL | MOD_ALT | MOD_SHIFT);
    }
}
