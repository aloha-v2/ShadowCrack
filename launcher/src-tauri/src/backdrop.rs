//! Оформление окна: эффект фона (Acrylic / Mica) и скругление углов средствами Windows.

use serde::Serialize;
use tauri::{State, WebviewWindow};

#[cfg(windows)]
use crate::logging;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    Mica,
    Acrylic,
    /// Эффект недоступен или не применился — фронт рисует непрозрачный фон.
    Solid,
}

/// Ненулевой `radius` нужен только для запасного CSS-скругления без нативной рамки.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct WindowStyle {
    pub backdrop: Backdrop,
    pub radius: u32,
}

pub struct WindowStyleState(pub WindowStyle);

/// Windows 11 21H2.
#[cfg(windows)]
const WIN11_BUILD: u32 = 22000;
/// Windows 10 1809 — первая сборка, где Acrylic работает стабильно.
#[cfg(windows)]
const WIN10_ACRYLIC_BUILD: u32 = 17763;
/// Какой эффект пробовать первым на Windows 11. Acrylic даёт заметное «матовое стекло»;
/// Mica стабильнее при ресайзе, но почти не виден. Меняется одной константой.
#[cfg(windows)]
const PREFER_MICA_ON_WIN11: bool = false;

/// Запасное скругление непрозрачного окна там, где углами не управляет DWM.
const SOLID_RADIUS: u32 = 18;

/// Настраиваем один раз. DWM обрезает весь WebView вместе с Acrylic/Mica и сам
/// снимает скругление при привязке (Snap) и разворачивании окна.
#[cfg(windows)]
fn configure_frame(window: &WebviewWindow) -> bool {
    use std::ffi::c_void;

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_COLOR_NONE: u32 = 0xffff_fffe;

    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(err) => {
            logging::warn(format!("Не удалось получить HWND окна: {err}"));
            return false;
        }
    };
    let set = |attribute: u32, value: u32| {
        // SAFETY: HWND принадлежит живому окну; DWM синхронно читает 4 байта
        // (COLORREF или DWM_WINDOW_CORNER_PREFERENCE) по валидному указателю.
        unsafe {
            DwmSetWindowAttribute(
                hwnd.0,
                attribute,
                std::ptr::from_ref(&value).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        }
    };
    let border = set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    if border < 0 {
        logging::warn(format!("Не удалось убрать рамку DWM (HRESULT {border:#x})"));
    }
    let hr = set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    if hr < 0 {
        logging::warn(format!("Скругление углов не применилось (HRESULT {hr:#x})"));
    }
    hr >= 0
}

#[cfg(windows)]
fn try_mica(window: &WebviewWindow) -> bool {
    match window_vibrancy::apply_mica(window, Some(true)) {
        Ok(()) => true,
        Err(err) => {
            logging::warn(format!("Mica не применился: {err}"));
            false
        }
    }
}

#[cfg(windows)]
fn try_acrylic(window: &WebviewWindow) -> bool {
    // Тёмный фиолетовый оттенок (RGBA), согласован с --window-bg на фронте.
    match window_vibrancy::apply_acrylic(window, Some((15, 13, 21, 100))) {
        Ok(()) => true,
        Err(err) => {
            logging::warn(format!("Acrylic не применился: {err}"));
            false
        }
    }
}

#[cfg(windows)]
pub fn apply(window: &WebviewWindow) -> WindowStyle {
    let build = windows_version::OsVersion::current().build;
    let is_win11 = build >= WIN11_BUILD;

    let mut backdrop = Backdrop::Solid;
    if is_win11 && PREFER_MICA_ON_WIN11 && try_mica(window) {
        backdrop = Backdrop::Mica;
    } else if build >= WIN10_ACRYLIC_BUILD && try_acrylic(window) {
        backdrop = Backdrop::Acrylic;
    } else if is_win11 && !PREFER_MICA_ON_WIN11 && try_mica(window) {
        backdrop = Backdrop::Mica;
    }

    let native_frame = is_win11 && configure_frame(window);
    // CSS всегда заполняет нативную рамку до края. Второе скругление в WebView
    // оставляло в квадратных углах Snap видимые участки нетонированного Acrylic.
    let radius = if !native_frame && backdrop == Backdrop::Solid {
        SOLID_RADIUS
    } else {
        0
    };

    WindowStyle { backdrop, radius }
}

#[cfg(not(windows))]
pub fn apply(_window: &WebviewWindow) -> WindowStyle {
    WindowStyle {
        backdrop: Backdrop::Solid,
        radius: SOLID_RADIUS,
    }
}

#[tauri::command]
pub fn get_window_style(state: State<'_, WindowStyleState>) -> WindowStyle {
    state.0
}
