use std::cell::{Cell, RefCell};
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
    COLORREF, CloseHandle, ERROR_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError,
    HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_MENU,
    COLOR_MENUTEXT, CreateBitmap, CreateDIBSection, CreateFontIndirectW, CreatePen,
    CreateSolidBrush, DEFAULT_GUI_FONT, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_LEFT, DT_NOCLIP,
    DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect, GetDC, GetStockObject,
    GetSysColor, HBRUSH, HDC, HFONT, HPEN, LineTo, MONITOR_DEFAULTTONEAREST, MonitorFromPoint,
    MoveToEx, PS_SOLID, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::{
    CloseThemeData, DRAWITEMSTRUCT, DrawThemeBackground, HTHEME, MC_CHECKMARKNORMAL, MCB_NORMAL,
    MEASUREITEMSTRUCT, MENU_POPUPBACKGROUND, MENU_POPUPCHECK, MENU_POPUPCHECKBACKGROUND,
    MENU_POPUPITEM, MENU_POPUPSEPARATOR, MPI_HOT, ODS_HOTLIGHT, ODS_SELECTED, ODT_MENU,
    OpenThemeData,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI,
    OpenThemeDataForDpi, SystemParametersInfoForDpi,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, CW_USEDEFAULT, CreateIconIndirect, CreatePopupMenu,
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW,
    FindWindowW, GWLP_USERDATA, GetCursorPos, GetMessageW, GetWindowLongPtrW, HICON, HMENU,
    HWND_NOTOPMOST, HWND_TOPMOST, ICONINFO, InsertMenuItemW, IsIconic, IsWindowVisible, MENUINFO,
    MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED, MFS_ENABLED, MFS_UNCHECKED, MFT_OWNERDRAW,
    MFT_SEPARATOR, MIIM_DATA, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_SUBMENU, MIM_BACKGROUND, MSG,
    NONCLIENTMETRICSW, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SM_CXMENUCHECK, SPI_GETHIGHCONTRAST, SPI_GETNONCLIENTMETRICS, SW_RESTORE, SW_SHOW,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetMenuInfo,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
    WM_DESTROY, WM_DRAWITEM, WM_HOTKEY, WM_LBUTTONUP, WM_MEASUREITEM, WM_NULL, WM_RBUTTONUP,
    WNDCLASSEXW, WS_OVERLAPPED,
};

use crate::capture::CaptureController;
use crate::config::{AppConfig, HotkeyBinding};
use crate::i18n::{
    UiLocale, format_tray_cancel_countdown, format_tray_capture_delayed_label,
    format_tray_countdown_tooltip, tray_always_on_top_label, tray_capture_now_label,
    tray_exit_label, tray_manage_ocr_models_label, tray_no_models_installed_label,
    tray_settings_label, tray_switch_ocr_model_submenu_label, tray_toggle_visibility_label,
};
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
const ID_TRAY_OCR_SETTINGS: usize = 1008;
pub const ID_TRAY_OCR_MODEL_BASE: u32 = 2000;
const ID_TRAY_OCR_MODEL_MAX_COUNT: usize = 64;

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

pub use crate::i18n::HotkeyFailReason;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum HotkeyRegStatus {
    #[default]
    Disabled,
    Registered,
    Failed(HotkeyFailReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySharedSnapshot {
    pub app_language: UiLocale,
    pub ocr_delay_secs: u32,
    pub always_on_top: bool,
    pub close_to_tray: bool,
    pub toggle_window_hotkey: HotkeyBinding,
    pub ocr_capture_hotkey: HotkeyBinding,
    pub installed_ocr_models: Vec<(String, String)>,
    pub active_ocr_model_id: String,
}

impl TraySharedSnapshot {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            app_language: cfg.app_language,
            ocr_delay_secs: cfg.ocr_delay_secs,
            always_on_top: cfg.always_on_top,
            close_to_tray: cfg.close_to_tray,
            toggle_window_hotkey: cfg.toggle_window_hotkey.clone(),
            ocr_capture_hotkey: cfg.ocr_capture_hotkey.clone(),
            installed_ocr_models: Vec::new(),
            active_ocr_model_id: cfg.active_ocr_model_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    ShowAndFocusWindow,
    HideWindowToTray,
    OpenSettings,
    OpenOcrSettings,
    SetAlwaysOnTop(bool),
    SelectOcrModel(String),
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
    window_hidden_ref: Arc<Mutex<Arc<AtomicBool>>>,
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
        let window_hidden_ref = Arc::new(Mutex::new(Arc::new(AtomicBool::new(false))));
        let exit_requested = Arc::new(AtomicBool::new(false));
        let helper_hwnd = Arc::new(AtomicIsize::new(0));
        let (evt_tx, evt_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<isize>(1);

        let shared_bg = Arc::clone(&shared);
        let capture_bg = Arc::clone(&capture_ctrl);
        let hidden_bg = Arc::clone(&window_hidden_ref);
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
                    hidden_bg,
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
            window_hidden_ref,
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
        {
            let mut hidden_guard = self
                .window_hidden_ref
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *hidden_guard = ctrl.window_hidden_arc();
        }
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

    #[allow(dead_code)]
    pub fn sync_config(&self, cfg: &AppConfig) {
        let existing_models = self
            .shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .installed_ocr_models
            .clone();
        self.sync_state(cfg, existing_models);
    }

    pub fn sync_state(&self, cfg: &AppConfig, installed_ocr_models: Vec<(String, String)>) {
        let mut next = TraySharedSnapshot::from_config(cfg);
        next.installed_ocr_models = installed_ocr_models;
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
    window_hidden_ref: Arc<Mutex<Arc<AtomicBool>>>,
    exit_requested: Arc<AtomicBool>,
    evt_tx: Sender<TrayEvent>,
    nid: RefCell<NOTIFYICONDATAW>,
    nid_added: Cell<bool>,
    base_hicon: Cell<HICON>,
    countdown_hicon: Cell<HICON>,
    wake_msg_id: u32,
    taskbar_created_msg_id: u32,
    menu_open: Cell<bool>,
    active_menu: RefCell<Option<ActiveTrayMenu>>,
}

impl HelperWindowState {
    fn is_window_hidden(&self) -> bool {
        self.window_hidden_ref
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .load(Ordering::SeqCst)
    }

    fn set_window_hidden(&self, hidden: bool) {
        self.window_hidden_ref
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .store(hidden, Ordering::SeqCst);
    }
}

const fn rgb_colorref(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn scale_by_dpi(px_at_96: i32, dpi: u32) -> i32 {
    let safe_dpi = dpi.max(96) as i32;
    (px_at_96 * safe_dpi + 48) / 96
}

// White-UI popup menu palette matching classic Win32 `UxTheme("MENU")` / Chromium / Qt tray menus:
// `#F9F9F9` light background + `#95CDFB` high-visibility sky-blue hover highlight.
const TRAY_MENU_BG_COLOR: COLORREF = rgb_colorref(249, 249, 249);
const TRAY_MENU_HOVER_COLOR: COLORREF = rgb_colorref(149, 205, 251);
const TRAY_MENU_TEXT_COLOR: COLORREF = rgb_colorref(0, 0, 0);
const TRAY_MENU_SEPARATOR_COLOR: COLORREF = rgb_colorref(215, 215, 215);

#[derive(Debug, Clone)]
enum TrayMenuItemSpec {
    Action {
        id: usize,
        label_utf16: Vec<u16>,
        checked: bool,
    },
    Separator,
    Submenu {
        label_utf16: Vec<u16>,
        children: Vec<TrayMenuItemSpec>,
    },
}

impl TrayMenuItemSpec {
    fn action(id: usize, label: &str, checked: bool) -> Self {
        Self::Action {
            id,
            label_utf16: label.encode_utf16().collect(),
            checked,
        }
    }

    fn submenu(label: &str, children: Vec<TrayMenuItemSpec>) -> Self {
        Self::Submenu {
            label_utf16: label.encode_utf16().collect(),
            children,
        }
    }
}

#[derive(Debug, Clone)]
enum FlatTrayDrawItem {
    Action {
        id: usize,
        label_utf16: Vec<u16>,
        checked: bool,
    },
    Separator,
    SubmenuParent {
        label_utf16: Vec<u16>,
        child_indices: Vec<usize>,
    },
}

fn flatten_menu_specs(
    specs: &[TrayMenuItemSpec],
    flat_out: &mut Vec<FlatTrayDrawItem>,
) -> Vec<usize> {
    let mut level_indices = Vec::with_capacity(specs.len());
    for spec in specs {
        match spec {
            TrayMenuItemSpec::Action {
                id,
                label_utf16,
                checked,
            } => {
                let idx = flat_out.len();
                flat_out.push(FlatTrayDrawItem::Action {
                    id: *id,
                    label_utf16: label_utf16.clone(),
                    checked: *checked,
                });
                level_indices.push(idx);
            }
            TrayMenuItemSpec::Separator => {
                let idx = flat_out.len();
                flat_out.push(FlatTrayDrawItem::Separator);
                level_indices.push(idx);
            }
            TrayMenuItemSpec::Submenu {
                label_utf16,
                children,
            } => {
                let parent_idx = flat_out.len();
                flat_out.push(FlatTrayDrawItem::Separator);
                let child_indices = flatten_menu_specs(children, flat_out);
                flat_out[parent_idx] = FlatTrayDrawItem::SubmenuParent {
                    label_utf16: label_utf16.clone(),
                    child_indices,
                };
                level_indices.push(parent_idx);
            }
        }
    }
    level_indices
}

#[repr(C)]
struct Win32HighContrastW {
    cb_size: u32,
    dw_flags: u32,
    lpsz_default_scheme: *mut u16,
}

const HCF_HIGHCONTRASTON_FLAG: u32 = 0x0000_0001;

unsafe fn is_system_high_contrast() -> bool {
    let mut hc = Win32HighContrastW {
        cb_size: size_of::<Win32HighContrastW>() as u32,
        dw_flags: 0,
        lpsz_default_scheme: null_mut(),
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cb_size,
            (&mut hc as *mut Win32HighContrastW).cast::<c_void>(),
            0,
        )
    };
    ok != 0 && (hc.dw_flags & HCF_HIGHCONTRASTON_FLAG) != 0
}

unsafe fn query_dpi_for_cursor_point(pt: POINT, fallback_hwnd: HWND) -> u32 {
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    if !hmon.is_null() {
        let mut dpi_x: u32 = 0;
        let mut dpi_y: u32 = 0;
        if unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } == 0
            && dpi_x >= 96
        {
            return dpi_x;
        }
    }
    if !fallback_hwnd.is_null() {
        let win_dpi = unsafe { GetDpiForWindow(fallback_hwnd) };
        if win_dpi >= 96 {
            return win_dpi;
        }
    }
    let sys_dpi = unsafe { GetDpiForSystem() };
    if sys_dpi >= 96 { sys_dpi } else { 96 }
}

struct ActiveTrayMenu {
    dpi: u32,
    high_contrast: bool,
    htheme: HTHEME,
    hfont: HFONT,
    owns_font: bool,
    bg_brush: HBRUSH,
    hover_brush: HBRUSH,
    sep_pen: HPEN,
    text_color: COLORREF,
    hover_text_color: COLORREF,
    root_indices: Vec<usize>,
    flat_items: Vec<FlatTrayDrawItem>,
}

impl ActiveTrayMenu {
    unsafe fn new(dpi: u32, items: Vec<TrayMenuItemSpec>) -> Self {
        let safe_dpi = dpi.max(96);
        let high_contrast = unsafe { is_system_high_contrast() };

        // Explicitly open classic `"MENU"` theme (NOT Windows 11's `"ImmersiveStart::Menu"` whose
        // `#F0F0F0` on `#F9F9F9` hover state is nearly invisible) to render standard sky-blue hover.
        let menu_class = encode_utf16_null("MENU");
        let htheme = if high_contrast {
            0
        } else {
            let themed = unsafe { OpenThemeDataForDpi(null_mut(), menu_class.as_ptr(), safe_dpi) };
            if themed != 0 {
                themed
            } else {
                unsafe { OpenThemeData(null_mut(), menu_class.as_ptr()) }
            }
        };

        let mut ncm: NONCLIENTMETRICSW = unsafe { zeroed() };
        ncm.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
        let mut hfont: HFONT = null_mut();
        let mut owns_font = false;
        if unsafe {
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS,
                ncm.cbSize,
                (&mut ncm as *mut NONCLIENTMETRICSW).cast::<c_void>(),
                0,
                safe_dpi,
            )
        } != 0
        {
            let created = unsafe { CreateFontIndirectW(&ncm.lfMenuFont) };
            if !created.is_null() {
                hfont = created;
                owns_font = true;
            }
        }
        if hfont.is_null() {
            hfont = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
        }

        let (bg_color, hover_color, text_color, hover_text_color, sep_color) = if high_contrast {
            unsafe {
                (
                    GetSysColor(COLOR_MENU),
                    GetSysColor(COLOR_HIGHLIGHT),
                    GetSysColor(COLOR_MENUTEXT),
                    GetSysColor(COLOR_HIGHLIGHTTEXT),
                    GetSysColor(COLOR_MENUTEXT),
                )
            }
        } else {
            (
                TRAY_MENU_BG_COLOR,
                TRAY_MENU_HOVER_COLOR,
                TRAY_MENU_TEXT_COLOR,
                TRAY_MENU_TEXT_COLOR,
                TRAY_MENU_SEPARATOR_COLOR,
            )
        };

        let bg_brush = unsafe { CreateSolidBrush(bg_color) };
        let hover_brush = unsafe { CreateSolidBrush(hover_color) };
        let sep_pen = unsafe { CreatePen(PS_SOLID, 1, sep_color) };

        let mut flat_items = Vec::new();
        let root_indices = flatten_menu_specs(&items, &mut flat_items);

        Self {
            dpi: safe_dpi,
            high_contrast,
            htheme,
            hfont,
            owns_font,
            bg_brush,
            hover_brush,
            sep_pen,
            text_color,
            hover_text_color,
            root_indices,
            flat_items,
        }
    }

    fn gutter_width(&self) -> i32 {
        scale_by_dpi(28, self.dpi)
    }

    fn text_gap(&self) -> i32 {
        scale_by_dpi(4, self.dpi)
    }

    fn right_padding(&self) -> i32 {
        scale_by_dpi(28, self.dpi)
    }

    fn submenu_arrow_padding(&self) -> i32 {
        scale_by_dpi(20, self.dpi)
    }

    unsafe fn apply_menu_bg_brush(&self, hmenu: HMENU) {
        if !self.bg_brush.is_null() {
            let menu_info = MENUINFO {
                cbSize: size_of::<MENUINFO>() as u32,
                fMask: MIM_BACKGROUND,
                dwStyle: 0,
                cyMax: 0,
                hbrBack: self.bg_brush,
                dwContextHelpID: 0,
                dwMenuData: 0,
            };
            unsafe {
                SetMenuInfo(hmenu, &menu_info);
            }
        }
    }

    unsafe fn populate_hmenu_indices(&self, hmenu: HMENU, indices: &[usize]) {
        unsafe {
            self.apply_menu_bg_brush(hmenu);
        }

        for (pos, &flat_idx) in indices.iter().enumerate() {
            let Some(item) = self.flat_items.get(flat_idx) else {
                continue;
            };
            let mut mii: MENUITEMINFOW = unsafe { zeroed() };
            mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
            // Use 1-based `dwItemData` across all root + submenu items so `0` never aliases item #1.
            mii.dwItemData = flat_idx + 1;

            match item {
                FlatTrayDrawItem::Action { id, checked, .. } => {
                    mii.fMask = MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_DATA;
                    mii.fType = MFT_OWNERDRAW;
                    mii.wID = *id as u32;
                    mii.fState = MFS_ENABLED | if *checked { MFS_CHECKED } else { MFS_UNCHECKED };
                }
                FlatTrayDrawItem::Separator => {
                    mii.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_DATA;
                    mii.fType = MFT_OWNERDRAW | MFT_SEPARATOR;
                    mii.fState = MFS_DISABLED;
                }
                FlatTrayDrawItem::SubmenuParent { child_indices, .. } => {
                    let child_hmenu = unsafe { CreatePopupMenu() };
                    if child_hmenu.is_null() {
                        continue;
                    }
                    unsafe {
                        self.populate_hmenu_indices(child_hmenu, child_indices);
                    }
                    mii.fMask = MIIM_FTYPE | MIIM_SUBMENU | MIIM_STATE | MIIM_DATA;
                    mii.fType = MFT_OWNERDRAW;
                    mii.fState = MFS_ENABLED;
                    mii.hSubMenu = child_hmenu;
                }
            }

            let inserted = unsafe { InsertMenuItemW(hmenu, pos as u32, 1, &mii) };
            if inserted == 0 && !mii.hSubMenu.is_null() {
                unsafe {
                    DestroyMenu(mii.hSubMenu);
                }
            }
        }
    }

    unsafe fn populate_hmenu(&self, hmenu: HMENU) {
        unsafe {
            self.populate_hmenu_indices(hmenu, &self.root_indices);
        }
    }

    unsafe fn measure_item(&self, item_data: usize, reference_hwnd: HWND) -> Option<(u32, u32)> {
        let idx = item_data.checked_sub(1)?;
        let item = self.flat_items.get(idx)?;

        match item {
            FlatTrayDrawItem::Separator => Some((1, scale_by_dpi(9, self.dpi) as u32)),
            FlatTrayDrawItem::Action { label_utf16, .. }
            | FlatTrayDrawItem::SubmenuParent { label_utf16, .. } => {
                let is_submenu = matches!(item, FlatTrayDrawItem::SubmenuParent { .. });
                let hdc = unsafe { GetDC(reference_hwnd) };
                let (text_w, text_h) = if !hdc.is_null() {
                    let old_font = if !self.hfont.is_null() {
                        unsafe { SelectObject(hdc, self.hfont) }
                    } else {
                        null_mut()
                    };
                    let mut calc_rc = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    if !label_utf16.is_empty() {
                        unsafe {
                            DrawTextW(
                                hdc,
                                label_utf16.as_ptr(),
                                label_utf16.len() as i32,
                                &mut calc_rc,
                                DT_CALCRECT | DT_SINGLELINE,
                            );
                        }
                    }
                    if !old_font.is_null() {
                        unsafe {
                            SelectObject(hdc, old_font);
                        }
                    }
                    unsafe {
                        ReleaseDC(reference_hwnd, hdc);
                    }
                    (
                        (calc_rc.right - calc_rc.left).max(0),
                        (calc_rc.bottom - calc_rc.top).max(scale_by_dpi(16, self.dpi)),
                    )
                } else {
                    (
                        label_utf16.len() as i32 * scale_by_dpi(12, self.dpi),
                        scale_by_dpi(16, self.dpi),
                    )
                };

                let row_height =
                    (text_h + scale_by_dpi(10, self.dpi)).max(scale_by_dpi(26, self.dpi));
                let extra_arrow_pad = if is_submenu {
                    self.submenu_arrow_padding()
                } else {
                    0
                };
                let desired_total_width = self.gutter_width()
                    + self.text_gap()
                    + text_w
                    + self.right_padding()
                    + extra_arrow_pad;
                // Win32 automatically adds `SM_CXMENUCHECK` to `MEASUREITEMSTRUCT::itemWidth` for `ODT_MENU`.
                let sys_check_w =
                    unsafe { GetSystemMetricsForDpi(SM_CXMENUCHECK, self.dpi) }.max(0);
                let reported_width = desired_total_width
                    .saturating_sub(sys_check_w)
                    .max(scale_by_dpi(110, self.dpi));

                Some((reported_width as u32, row_height as u32))
            }
        }
    }

    unsafe fn draw_item(&self, dis: &DRAWITEMSTRUCT) -> bool {
        let Some(idx) = dis.itemData.checked_sub(1) else {
            return false;
        };
        let Some(item) = self.flat_items.get(idx) else {
            return false;
        };
        let hdc: HDC = dis.hDC;
        if hdc.is_null() {
            return false;
        }
        let rc = dis.rcItem;

        // 1. Paint clean menu background across the entire item slot.
        if self.htheme != 0 && !self.high_contrast {
            let hr = unsafe {
                DrawThemeBackground(self.htheme, hdc, MENU_POPUPBACKGROUND, 0, &rc, null())
            };
            if hr < 0 && !self.bg_brush.is_null() {
                unsafe {
                    FillRect(hdc, &rc, self.bg_brush);
                }
            }
        } else if !self.bg_brush.is_null() {
            unsafe {
                FillRect(hdc, &rc, self.bg_brush);
            }
        }

        match item {
            FlatTrayDrawItem::Separator => {
                let sep_left = rc.left + self.gutter_width();
                let sep_right = (rc.right - scale_by_dpi(4, self.dpi)).max(sep_left + 1);
                let mut drew_themed = false;
                if self.htheme != 0 && !self.high_contrast {
                    let rc_sep = RECT {
                        left: sep_left,
                        top: rc.top,
                        right: sep_right,
                        bottom: rc.bottom,
                    };
                    drew_themed = unsafe {
                        DrawThemeBackground(
                            self.htheme,
                            hdc,
                            MENU_POPUPSEPARATOR,
                            0,
                            &rc_sep,
                            null(),
                        )
                    } >= 0;
                }
                if !drew_themed && !self.sep_pen.is_null() {
                    let y = rc.top + (rc.bottom - rc.top) / 2;
                    let old_pen = unsafe { SelectObject(hdc, self.sep_pen) };
                    unsafe {
                        MoveToEx(hdc, sep_left, y, null_mut());
                        LineTo(hdc, sep_right, y);
                        if !old_pen.is_null() {
                            SelectObject(hdc, old_pen);
                        }
                    }
                }
            }
            FlatTrayDrawItem::Action {
                label_utf16,
                checked,
                ..
            } => {
                let is_hovered = (dis.itemState & (ODS_SELECTED | ODS_HOTLIGHT)) != 0;
                unsafe {
                    self.paint_hover_check_and_label(
                        hdc,
                        &rc,
                        label_utf16,
                        *checked,
                        is_hovered,
                        false,
                    );
                }
            }
            FlatTrayDrawItem::SubmenuParent { label_utf16, .. } => {
                let is_hovered = (dis.itemState & (ODS_SELECTED | ODS_HOTLIGHT)) != 0;
                unsafe {
                    self.paint_hover_check_and_label(
                        hdc,
                        &rc,
                        label_utf16,
                        false,
                        is_hovered,
                        true,
                    );
                }
            }
        }

        true
    }

    unsafe fn paint_hover_check_and_label(
        &self,
        hdc: HDC,
        rc: &RECT,
        label_utf16: &[u16],
        checked: bool,
        is_hovered: bool,
        reserve_submenu_arrow: bool,
    ) {
        // 2. Paint high-visibility sky-blue hover highlight (`#95CDFB`) when selected/hovered.
        if is_hovered {
            let mut drew_themed_hot = false;
            if self.htheme != 0 && !self.high_contrast {
                drew_themed_hot = unsafe {
                    DrawThemeBackground(self.htheme, hdc, MENU_POPUPITEM, MPI_HOT, rc, null())
                } >= 0;
            }
            if !drew_themed_hot && !self.hover_brush.is_null() {
                unsafe {
                    FillRect(hdc, rc, self.hover_brush);
                }
            }
        }

        // 3. Paint checkmark for active toggle / radio items.
        if checked {
            let gutter_w = self.gutter_width();
            let row_h = (rc.bottom - rc.top).max(1);
            let check_box = scale_by_dpi(22, self.dpi).min(gutter_w).min(row_h);
            let chk_left = rc.left + (gutter_w - check_box) / 2;
            let chk_top = rc.top + (row_h - check_box) / 2;
            let mut rc_check = RECT {
                left: chk_left,
                top: chk_top,
                right: chk_left + check_box,
                bottom: chk_top + check_box,
            };

            let mut drew_themed_check = false;
            if self.htheme != 0 && !self.high_contrast {
                if !is_hovered {
                    let _ = unsafe {
                        DrawThemeBackground(
                            self.htheme,
                            hdc,
                            MENU_POPUPCHECKBACKGROUND,
                            MCB_NORMAL,
                            &rc_check,
                            null(),
                        )
                    };
                }
                drew_themed_check = unsafe {
                    DrawThemeBackground(
                        self.htheme,
                        hdc,
                        MENU_POPUPCHECK,
                        MC_CHECKMARKNORMAL,
                        &rc_check,
                        null(),
                    )
                } >= 0;
            }

            if !drew_themed_check {
                let check_glyph: [u16; 1] = [0x2713];
                let old_font = if !self.hfont.is_null() {
                    unsafe { SelectObject(hdc, self.hfont) }
                } else {
                    null_mut()
                };
                let fg = if is_hovered {
                    self.hover_text_color
                } else {
                    self.text_color
                };
                unsafe {
                    SetBkMode(hdc, TRANSPARENT as i32);
                    SetTextColor(hdc, fg);
                    DrawTextW(
                        hdc,
                        check_glyph.as_ptr(),
                        check_glyph.len() as i32,
                        &mut rc_check,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP,
                    );
                    if !old_font.is_null() {
                        SelectObject(hdc, old_font);
                    }
                }
            }
        }

        // 4. Paint crisp menu label text.
        if !label_utf16.is_empty() {
            let old_font = if !self.hfont.is_null() {
                unsafe { SelectObject(hdc, self.hfont) }
            } else {
                null_mut()
            };
            let fg = if is_hovered {
                self.hover_text_color
            } else {
                self.text_color
            };
            let right_inset = if reserve_submenu_arrow {
                scale_by_dpi(8, self.dpi) + self.submenu_arrow_padding()
            } else {
                scale_by_dpi(8, self.dpi)
            };
            let mut rc_text = RECT {
                left: rc.left + self.gutter_width() + self.text_gap(),
                top: rc.top,
                right: (rc.right - right_inset).max(rc.left + 1),
                bottom: rc.bottom,
            };
            unsafe {
                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, fg);
                DrawTextW(
                    hdc,
                    label_utf16.as_ptr(),
                    label_utf16.len() as i32,
                    &mut rc_text,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP,
                );
                if !old_font.is_null() {
                    SelectObject(hdc, old_font);
                }
            }
        }
    }
}

impl Drop for ActiveTrayMenu {
    fn drop(&mut self) {
        unsafe {
            if self.htheme != 0 {
                CloseThemeData(self.htheme);
                self.htheme = 0;
            }
            if self.owns_font && !self.hfont.is_null() {
                DeleteObject(self.hfont);
                self.hfont = null_mut();
            }
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
                self.bg_brush = null_mut();
            }
            if !self.hover_brush.is_null() {
                DeleteObject(self.hover_brush);
                self.hover_brush = null_mut();
            }
            if !self.sep_pen.is_null() {
                DeleteObject(self.sep_pen);
                self.sep_pen = null_mut();
            }
        }
    }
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

/// CRITICAL INVARIANT: Never call `egui_ctx.request_repaint()` when `window_hidden == true` or
/// `IsWindowVisible(main_hwnd) == 0`, because `eframe 0.31.1` + `winit 0.30.13` sets `ControlFlow::Poll`
/// and waits for `WM_PAINT`, which Win32 never synthesizes on hidden (`SW_HIDE`) windows.
unsafe fn request_repaint_if_main_visible(state: &HelperWindowState) {
    if !state.is_window_hidden()
        && !state.main_hwnd.is_null()
        && unsafe { IsWindowVisible(state.main_hwnd) } != 0
    {
        state.egui_ctx.request_repaint();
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
            HotkeyRegStatus::Failed(HotkeyFailReason::AlreadyInUse)
        } else {
            HotkeyRegStatus::Failed(HotkeyFailReason::Win32Error(err))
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
            HotkeyRegStatus::Failed(HotkeyFailReason::DuplicateToggleHotkey)
        } else {
            unsafe { register_single_hotkey(helper_hwnd, HOTKEY_ID_OCR_CAPTURE, &ocr_binding) }
        };

    let _ = state.evt_tx.send(TrayEvent::HotkeyStatusUpdated {
        toggle_status,
        ocr_status,
    });
    unsafe {
        request_repaint_if_main_visible(state);
    }
}

unsafe fn toggle_main_window_visibility(state: &HelperWindowState) {
    if unsafe { is_main_window_visible_on_screen(state.main_hwnd) } {
        let _ = state.evt_tx.send(TrayEvent::HideWindowToTray);
        unsafe {
            request_repaint_if_main_visible(state);
        }
    } else {
        unsafe {
            safe_wake_main_window(state.main_hwnd);
        }
        state.set_window_hidden(false);
        let _ = state.evt_tx.send(TrayEvent::ShowAndFocusWindow);
        unsafe {
            request_repaint_if_main_visible(state);
        }
    }
}

unsafe fn show_tray_context_menu(helper_hwnd: HWND, state: &HelperWindowState) {
    if state.menu_open.get() {
        return;
    }
    state.menu_open.set(true);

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
        state.menu_open.set(false);
        return;
    }

    let locale = snap.app_language;
    let toggle_label = tray_toggle_visibility_label(visible_on_screen, locale);
    let mut specs = Vec::with_capacity(11);
    specs.push(TrayMenuItemSpec::action(
        ID_TRAY_TOGGLE_VIS,
        toggle_label,
        false,
    ));
    specs.push(TrayMenuItemSpec::Separator);
    if active_countdown > 0 {
        specs.push(TrayMenuItemSpec::action(
            ID_TRAY_CANCEL_COUNTDOWN,
            &format_tray_cancel_countdown(active_countdown, locale),
            false,
        ));
        specs.push(TrayMenuItemSpec::Separator);
    }
    specs.push(TrayMenuItemSpec::action(
        ID_TRAY_OCR_NOW,
        tray_capture_now_label(locale),
        false,
    ));
    specs.push(TrayMenuItemSpec::action(
        ID_TRAY_OCR_DELAY,
        &format_tray_capture_delayed_label(snap.ocr_delay_secs, locale),
        false,
    ));

    let ocr_submenu_children = if snap.installed_ocr_models.is_empty() {
        vec![TrayMenuItemSpec::action(
            ID_TRAY_OCR_SETTINGS,
            tray_no_models_installed_label(locale),
            false,
        )]
    } else {
        let mut children =
            Vec::with_capacity(snap.installed_ocr_models.len().min(ID_TRAY_OCR_MODEL_MAX_COUNT) + 2);
        for (idx, (model_id, display_name)) in snap
            .installed_ocr_models
            .iter()
            .take(ID_TRAY_OCR_MODEL_MAX_COUNT)
            .enumerate()
        {
            children.push(TrayMenuItemSpec::action(
                (ID_TRAY_OCR_MODEL_BASE as usize) + idx,
                display_name,
                model_id == &snap.active_ocr_model_id,
            ));
        }
        children.push(TrayMenuItemSpec::Separator);
        children.push(TrayMenuItemSpec::action(
            ID_TRAY_OCR_SETTINGS,
            tray_manage_ocr_models_label(locale),
            false,
        ));
        children
    };
    specs.push(TrayMenuItemSpec::submenu(
        tray_switch_ocr_model_submenu_label(locale),
        ocr_submenu_children,
    ));

    specs.push(TrayMenuItemSpec::Separator);
    specs.push(TrayMenuItemSpec::action(
        ID_TRAY_ALWAYS_ON_TOP,
        tray_always_on_top_label(locale),
        snap.always_on_top,
    ));
    specs.push(TrayMenuItemSpec::action(
        ID_TRAY_SETTINGS,
        tray_settings_label(locale),
        false,
    ));
    specs.push(TrayMenuItemSpec::Separator);
    specs.push(TrayMenuItemSpec::action(
        ID_TRAY_EXIT,
        tray_exit_label(locale),
        false,
    ));

    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut pt);
    }
    let menu_dpi = unsafe { query_dpi_for_cursor_point(pt, helper_hwnd) };
    let active_menu = unsafe { ActiveTrayMenu::new(menu_dpi, specs) };
    unsafe {
        active_menu.populate_hmenu(hmenu);
    }
    *state.active_menu.borrow_mut() = Some(active_menu);

    unsafe {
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
        // Destroy `hmenu` BEFORE dropping `active_menu` so `MENUINFO::hbrBack` stays valid.
        DestroyMenu(hmenu);
    }
    *state.active_menu.borrow_mut() = None;

    state.menu_open.set(false);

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
                ctrl.trigger_capture(0, OcrTriggerSource::TrayMenu, locale);
            }
        }
        ID_TRAY_OCR_DELAY => {
            if let Some(ctrl) = &ctrl_opt {
                ctrl.trigger_capture(snap.ocr_delay_secs, OcrTriggerSource::TrayMenu, locale);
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
                request_repaint_if_main_visible(state);
            }
        }
        ID_TRAY_SETTINGS => {
            unsafe {
                safe_wake_main_window(state.main_hwnd);
            }
            state.set_window_hidden(false);
            let _ = state.evt_tx.send(TrayEvent::OpenSettings);
            unsafe {
                request_repaint_if_main_visible(state);
            }
        }
        ID_TRAY_OCR_SETTINGS => {
            unsafe {
                safe_wake_main_window(state.main_hwnd);
            }
            state.set_window_hidden(false);
            let _ = state.evt_tx.send(TrayEvent::OpenOcrSettings);
            unsafe {
                request_repaint_if_main_visible(state);
            }
        }
        ID_TRAY_EXIT => {
            state.exit_requested.store(true, Ordering::SeqCst);
            state.set_window_hidden(false);
            let _ = state.evt_tx.send(TrayEvent::ExitRequested);
            if !state.main_hwnd.is_null() {
                unsafe {
                    if IsWindowVisible(state.main_hwnd) == 0 {
                        ShowWindow(state.main_hwnd, SW_SHOWNOACTIVATE);
                    }
                    PostMessageW(state.main_hwnd, WM_CLOSE, 0, 0);
                    request_repaint_if_main_visible(state);
                }
            }
        }
        model_cmd
            if model_cmd >= (ID_TRAY_OCR_MODEL_BASE as usize)
                && model_cmd < (ID_TRAY_OCR_MODEL_BASE as usize) + ID_TRAY_OCR_MODEL_MAX_COUNT =>
        {
            let model_idx = model_cmd - (ID_TRAY_OCR_MODEL_BASE as usize);
            if let Some((selected_id, _)) = snap.installed_ocr_models.get(model_idx) {
                {
                    let mut guard = state
                        .shared
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    guard.active_ocr_model_id = selected_id.clone();
                }
                if let Some(ctrl) = &ctrl_opt {
                    ctrl.set_active_ocr_model_id(selected_id.clone());
                }
                let _ = state
                    .evt_tx
                    .send(TrayEvent::SelectOcrModel(selected_id.clone()));
                unsafe {
                    request_repaint_if_main_visible(state);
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
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const HelperWindowState;
    if state_ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    // SAFETY: Use shared `&HelperWindowState` with interior mutability (`Cell`/`RefCell`) so
    // re-entrant Win32 dispatches inside `TrackPopupMenu` / `DestroyWindow` never alias `&mut`.
    let state = unsafe { &*state_ptr };

    match msg {
        WM_MEASUREITEM => {
            let mis_ptr = lparam as *mut MEASUREITEMSTRUCT;
            if !mis_ptr.is_null() {
                let mis = unsafe { &mut *mis_ptr };
                if mis.CtlType == ODT_MENU {
                    let measured = state
                        .active_menu
                        .borrow()
                        .as_ref()
                        .and_then(|menu| unsafe { menu.measure_item(mis.itemData, hwnd) });
                    if let Some((w, h)) = measured {
                        mis.itemWidth = w;
                        mis.itemHeight = h;
                        return 1;
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DRAWITEM => {
            let dis_ptr = lparam as *const DRAWITEMSTRUCT;
            if !dis_ptr.is_null() {
                let dis = unsafe { &*dis_ptr };
                if dis.CtlType == ODT_MENU {
                    let drawn = state
                        .active_menu
                        .borrow()
                        .as_ref()
                        .is_some_and(|menu| unsafe { menu.draw_item(dis) });
                    if drawn {
                        return 1;
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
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
                    let locale = state
                        .shared
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .app_language;
                    let ctrl_opt = state
                        .capture_ctrl
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .clone();
                    if let Some(ctrl) = ctrl_opt {
                        ctrl.trigger_capture(0, OcrTriggerSource::GlobalHotkey, locale);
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
                    let locale = state
                        .shared
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .app_language;
                    let prev_countdown = state.countdown_hicon.replace(new_hicon);
                    {
                        let mut nid = state.nid.borrow_mut();
                        nid.hIcon = new_hicon;
                        set_nid_tooltip(
                            &mut nid,
                            &format_tray_countdown_tooltip(TRAY_TOOLTIP, remaining_secs, locale),
                        );
                        if state.nid_added.get() {
                            unsafe {
                                Shell_NotifyIconW(NIM_MODIFY, &*nid);
                            }
                        }
                    }
                    if !prev_countdown.is_null() {
                        unsafe {
                            DestroyIcon(prev_countdown);
                        }
                    }
                }
            } else {
                let prev_countdown = state.countdown_hicon.replace(null_mut());
                {
                    let mut nid = state.nid.borrow_mut();
                    nid.hIcon = state.base_hicon.get();
                    set_nid_tooltip(&mut nid, TRAY_TOOLTIP);
                    if state.nid_added.get() {
                        unsafe {
                            Shell_NotifyIconW(NIM_MODIFY, &*nid);
                        }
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
                if state.nid_added.replace(false) {
                    let nid = state.nid.borrow();
                    Shell_NotifyIconW(NIM_DELETE, &*nid);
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
                state.set_window_hidden(false);
                let _ = state.evt_tx.send(TrayEvent::ShowAndFocusWindow);
                unsafe {
                    request_repaint_if_main_visible(state);
                }
                0
            } else if state.taskbar_created_msg_id != 0 && msg == state.taskbar_created_msg_id {
                let nid = state.nid.borrow();
                let added = unsafe { Shell_NotifyIconW(NIM_ADD, &*nid) != 0 };
                state.nid_added.set(added);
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
    window_hidden_ref: Arc<Mutex<Arc<AtomicBool>>>,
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

        let state = Box::new(HelperWindowState {
            main_hwnd: hwnd_from_raw(main_hwnd_raw),
            egui_ctx,
            shared,
            capture_ctrl,
            window_hidden_ref,
            exit_requested,
            evt_tx,
            nid: RefCell::new(nid),
            nid_added: Cell::new(nid_added),
            base_hicon: Cell::new(hicon),
            countdown_hicon: Cell::new(null_mut()),
            wake_msg_id,
            taskbar_created_msg_id,
            menu_open: Cell::new(false),
            active_menu: RefCell::new(None),
        });

        SetWindowLongPtrW(
            helper_hwnd,
            GWLP_USERDATA,
            (&*state as *const HelperWindowState) as isize,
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
        if state.nid_added.replace(false) {
            let nid = state.nid.borrow();
            Shell_NotifyIconW(NIM_DELETE, &*nid);
        }
        let prev_countdown = state.countdown_hicon.replace(null_mut());
        if !prev_countdown.is_null() {
            DestroyIcon(prev_countdown);
        }
        let prev_base = state.base_hicon.replace(null_mut());
        if !prev_base.is_null() {
            DestroyIcon(prev_base);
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

    unsafe fn render_menu_item_to_rgb24(
        menu: &ActiveTrayMenu,
        item_data: usize,
        item_state: u32,
        width: i32,
        height: i32,
    ) -> (usize, Vec<u8>) {
        use windows_sys::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC};

        let stride = ((width as usize) * 3 + 3) & !3;
        let buf_len = stride * (height as usize);

        let mut bmi: BITMAPINFO = unsafe { zeroed() };
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 24;
        bmi.bmiHeader.biCompression = BI_RGB;

        let hdc = unsafe { CreateCompatibleDC(null_mut()) };
        assert!(!hdc.is_null(), "CreateCompatibleDC must succeed");

        let mut bits_ptr: *mut c_void = null_mut();
        let hbm =
            unsafe { CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0) };
        assert!(
            !hbm.is_null() && !bits_ptr.is_null(),
            "CreateDIBSection 24bpp must succeed"
        );

        let old_bm = unsafe { SelectObject(hdc, hbm) };

        let dis = DRAWITEMSTRUCT {
            CtlType: ODT_MENU,
            CtlID: 0,
            itemID: 0,
            itemAction: 0,
            itemState: item_state,
            hwndItem: null_mut(),
            hDC: hdc,
            rcItem: RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            itemData: item_data,
        };

        assert!(
            unsafe { menu.draw_item(&dis) },
            "draw_item should succeed for valid 1-based item_data"
        );

        let raw = unsafe { std::slice::from_raw_parts(bits_ptr.cast::<u8>(), buf_len) }.to_vec();

        unsafe {
            if !old_bm.is_null() {
                SelectObject(hdc, old_bm);
            }
            DeleteObject(hbm);
            DeleteDC(hdc);
        }

        (stride, raw)
    }

    fn pixel_rgb_at(buf: &[u8], stride: usize, x: usize, y: usize) -> (u8, u8, u8) {
        let off = y * stride + x * 3;
        // 24bpp DIB stores pixels in BGR order.
        (buf[off + 2], buf[off + 1], buf[off])
    }

    #[test]
    fn owner_drawn_tray_menu_renders_high_contrast_light_blue_hover_and_skips_separators() {
        let specs = vec![
            TrayMenuItemSpec::action(ID_TRAY_OCR_NOW, "切り取り", false),
            TrayMenuItemSpec::Separator,
            TrayMenuItemSpec::action(ID_TRAY_ALWAYS_ON_TOP, "最前面固定", true),
        ];

        unsafe {
            let mut menu = ActiveTrayMenu::new(96, specs);
            if menu.high_contrast {
                return;
            }

            let w = 200;
            let h = 28;
            // Sample background area to the right of the label text so glyph pixels don't interfere.
            let sample_x = 185usize;
            let sample_y = 14usize;

            // 1. Unhovered item renders clean white/light background (`#F9F9F9`).
            let (stride, normal_buf) = render_menu_item_to_rgb24(&menu, 1, 0, w, h);
            let (bg_r, bg_g, bg_b) = pixel_rgb_at(&normal_buf, stride, sample_x, sample_y);
            assert!(
                bg_r >= 240 && bg_g >= 240 && bg_b >= 240,
                "Expected white-UI menu background, got RGB({bg_r}, {bg_g}, {bg_b})"
            );

            // 2. Hovered item (`ODS_SELECTED`) renders distinct sky-blue highlight (`#95CDFB`),
            // never Windows 11's faint `#F0F0F0` gray.
            let (_, hot_buf) = render_menu_item_to_rgb24(&menu, 1, ODS_SELECTED, w, h);
            let (hot_r, hot_g, hot_b) = pixel_rgb_at(&hot_buf, stride, sample_x, sample_y);
            assert!(
                hot_b >= 230
                    && hot_b > hot_r.saturating_add(50)
                    && bg_r.saturating_sub(hot_r) >= 50,
                "Expected high-visibility sky-blue hover highlight, got RGB({hot_r}, {hot_g}, {hot_b}) vs bg RGB({bg_r}, {bg_g}, {bg_b})"
            );

            // 3. Separator row never paints a hover highlight even if `ODS_SELECTED` is set.
            let (sep_stride, sep_buf) = render_menu_item_to_rgb24(&menu, 2, ODS_SELECTED, w, 9);
            let (sep_r, sep_g, sep_b) = pixel_rgb_at(&sep_buf, sep_stride, 10, 1);
            assert_eq!(
                (sep_r, sep_g, sep_b),
                (bg_r, bg_g, bg_b),
                "Separator background must remain unhighlighted"
            );

            // 4. Checked item paints dark checkmark pixels inside the left gutter.
            let (_, chk_buf) = render_menu_item_to_rgb24(&menu, 3, 0, w, h);
            let mut found_dark_check_pixel = false;
            for y in 2..(h as usize - 2) {
                for x in 2..(menu.gutter_width() as usize - 2) {
                    let (r, g, b) = pixel_rgb_at(&chk_buf, stride, x, y);
                    if r < 100 && g < 100 && b < 100 {
                        found_dark_check_pixel = true;
                        break;
                    }
                }
            }
            assert!(
                found_dark_check_pixel,
                "Checked menu item must draw visible checkmark glyph in left gutter"
            );

            // 5. GDI fallback (`htheme == 0`) also renders the exact sky-blue hover highlight (`#95CDFB`).
            if menu.htheme != 0 {
                CloseThemeData(menu.htheme);
                menu.htheme = 0;
            }
            let (_, fallback_hot_buf) = render_menu_item_to_rgb24(&menu, 1, ODS_SELECTED, w, h);
            let fallback_rgb = pixel_rgb_at(&fallback_hot_buf, stride, sample_x, sample_y);
            assert_eq!(fallback_rgb, (149, 205, 251));
        }
    }

    #[test]
    fn owner_drawn_tray_menu_measures_dpi_scaling_and_populates_win32_hmenu() {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetMenuItemCount;

        let specs = vec![
            TrayMenuItemSpec::action(ID_TRAY_TOGGLE_VIS, "ウィンドウを表示", false),
            TrayMenuItemSpec::Separator,
            TrayMenuItemSpec::action(
                ID_TRAY_CANCEL_COUNTDOWN,
                "切り取り待機を中止 (残り 15秒)",
                false,
            ),
            TrayMenuItemSpec::action(ID_TRAY_EXIT, "終了", false),
        ];

        unsafe {
            let menu_96 = ActiveTrayMenu::new(96, specs.clone());
            let menu_144 = ActiveTrayMenu::new(144, specs);

            // 1-based indexing guard: 0 and out-of-range return None.
            assert!(menu_96.measure_item(0, null_mut()).is_none());
            assert!(menu_96.measure_item(99, null_mut()).is_none());

            let (w_short_96, h_96) = menu_96.measure_item(4, null_mut()).unwrap();
            let (w_long_96, _) = menu_96.measure_item(3, null_mut()).unwrap();
            let (w_long_144, h_144) = menu_144.measure_item(3, null_mut()).unwrap();
            let (_, sep_h_96) = menu_96.measure_item(2, null_mut()).unwrap();
            let (_, sep_h_144) = menu_144.measure_item(2, null_mut()).unwrap();

            assert!(
                w_long_96 > w_short_96,
                "Longer countdown label ({w_long_96}) should measure wider than short label ({w_short_96})"
            );
            assert!(
                h_144 > h_96 && w_long_144 > w_long_96 && sep_h_144 > sep_h_96,
                "144 DPI metrics ({w_long_144}x{h_144}, sep {sep_h_144}) must scale above 96 DPI ({w_long_96}x{h_96}, sep {sep_h_96})"
            );

            let hmenu = CreatePopupMenu();
            assert!(!hmenu.is_null());
            menu_96.populate_hmenu(hmenu);
            assert_eq!(GetMenuItemCount(hmenu), 4);
            assert_ne!(DestroyMenu(hmenu), 0);
        }
    }

    #[test]
    fn owner_drawn_tray_submenu_populates_child_hmenu_and_renders_checked_ocr_items() {
        use std::collections::HashSet;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetMenuItemCount, GetMenuItemInfoW, GetSubMenu,
        };

        let specs = vec![
            TrayMenuItemSpec::action(ID_TRAY_OCR_NOW, "切り取り", false),
            TrayMenuItemSpec::submenu(
                "OCRモデル切替",
                vec![
                    TrayMenuItemSpec::action(
                        ID_TRAY_OCR_MODEL_BASE as usize,
                        "英語OCR (高耐性・複雑背景)",
                        true,
                    ),
                    TrayMenuItemSpec::action(
                        (ID_TRAY_OCR_MODEL_BASE as usize) + 1,
                        "日本語・英語 (標準印刷)",
                        false,
                    ),
                    TrayMenuItemSpec::Separator,
                    TrayMenuItemSpec::action(ID_TRAY_OCR_SETTINGS, "OCRモデル管理...", false),
                ],
            ),
            TrayMenuItemSpec::action(ID_TRAY_SETTINGS, "OCRモデル切替", false),
        ];

        unsafe {
            let menu = ActiveTrayMenu::new(96, specs);
            // Total flattened items: 3 root items + 4 submenu children = 7 items (1-based 1..=7)
            assert_eq!(menu.flat_items.len(), 7);

            // Submenu parent item (#2) reserves extra right padding for submenu arrow vs plain Action (#7) with same text
            let (w_submenu_parent, h_submenu_parent) = menu.measure_item(2, null_mut()).unwrap();
            let (w_plain_action, _) = menu.measure_item(7, null_mut()).unwrap();
            assert!(
                w_submenu_parent >= w_plain_action + 16,
                "Submenu parent width ({w_submenu_parent}) must reserve right arrow padding above plain action ({w_plain_action})"
            );
            assert!(h_submenu_parent >= 26);

            let root_hmenu = CreatePopupMenu();
            assert!(!root_hmenu.is_null());
            menu.populate_hmenu(root_hmenu);
            assert_eq!(GetMenuItemCount(root_hmenu), 3);

            // Verify child HMENU is attached at root index 1 ("OCRモデル切替") with 4 child items
            let child_hmenu = GetSubMenu(root_hmenu, 1);
            assert!(
                !child_hmenu.is_null(),
                "Expected valid child HMENU attached to submenu parent"
            );
            assert_eq!(GetMenuItemCount(child_hmenu), 4);

            // Verify every root and child item carries a unique 1-based `dwItemData`
            let mut seen_item_data = HashSet::new();
            for pos in 0..3 {
                let mut mii: MENUITEMINFOW = zeroed();
                mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
                mii.fMask = MIIM_DATA | MIIM_ID;
                assert_ne!(GetMenuItemInfoW(root_hmenu, pos, 1, &mut mii), 0);
                assert!(mii.dwItemData >= 1 && mii.dwItemData <= 7);
                assert!(seen_item_data.insert(mii.dwItemData));
                if pos == 2 {
                    assert_eq!(mii.wID, ID_TRAY_SETTINGS as u32);
                }
            }
            for pos in 0..4 {
                let mut mii: MENUITEMINFOW = zeroed();
                mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
                mii.fMask = MIIM_DATA | MIIM_ID | MIIM_STATE;
                assert_ne!(GetMenuItemInfoW(child_hmenu, pos, 1, &mut mii), 0);
                assert!(mii.dwItemData >= 1 && mii.dwItemData <= 7);
                assert!(seen_item_data.insert(mii.dwItemData));
                if pos == 0 {
                    assert_eq!(mii.wID, ID_TRAY_OCR_MODEL_BASE);
                    assert_ne!(mii.fState & MFS_CHECKED, 0);
                } else if pos == 1 {
                    assert_eq!(mii.wID, ID_TRAY_OCR_MODEL_BASE + 1);
                    assert_eq!(mii.fState & MFS_CHECKED, 0);
                } else if pos == 3 {
                    assert_eq!(mii.wID, ID_TRAY_OCR_SETTINGS as u32);
                }
            }
            assert_eq!(seen_item_data.len(), 7);

            // Offscreen DIB rendering of submenu parent (normal & hovered) and checked child item (#3)
            if !menu.high_contrast {
                let w = 240;
                let h = 28;
                let (stride, sub_hot_buf) = render_menu_item_to_rgb24(&menu, 2, ODS_SELECTED, w, h);
                let (hot_r, _hot_g, hot_b) = pixel_rgb_at(&sub_hot_buf, stride, 225, 14);
                assert!(
                    hot_b >= 230 && hot_b > hot_r.saturating_add(50),
                    "Hovered submenu parent must render sky-blue highlight"
                );

                let (_, checked_child_buf) = render_menu_item_to_rgb24(&menu, 3, 0, w, h);
                let mut found_check_px = false;
                for y in 2..(h as usize - 2) {
                    for x in 2..(menu.gutter_width() as usize - 2) {
                        let (r, g, b) = pixel_rgb_at(&checked_child_buf, stride, x, y);
                        if r < 100 && g < 100 && b < 100 {
                            found_check_px = true;
                            break;
                        }
                    }
                }
                assert!(
                    found_check_px,
                    "Checked OCR submenu item must render visible checkmark in left gutter"
                );
            }

            // Destroy root HMENU (which recursively destroys child HMENU) BEFORE dropping `ActiveTrayMenu`
            assert_ne!(DestroyMenu(root_hmenu), 0);
        }
    }
}
