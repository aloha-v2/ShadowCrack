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

/// Что фронту нужно знать об окне: какой эффект включён и какой радиус углов рисовать в CSS.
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

/// Радиус, которым Windows 11 скругляет окна сама (DWMWCP_ROUND).
#[cfg(windows)]
const WIN11_NATIVE_RADIUS: u32 = 8;
/// Радиус для непрозрачного окна без эффектов — тут углы действительно прозрачные.
const SOLID_RADIUS: u32 = 18;

#[cfg(windows)]
fn round_corners(window: &WebviewWindow) -> bool {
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
    const DWMWCP_ROUND: i32 = 2;

    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(err) => {
            logging::warn(format!("Не удалось получить HWND окна: {err}"));
            return false;
        }
    };
    let preference = DWMWCP_ROUND;
    // SAFETY: hwnd принадлежит живому окну, указатель на `preference` валиден на время вызова.
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd.0 as _,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        )
    };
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
    let rounded = is_win11 && round_corners(window);

    let mut backdrop = Backdrop::Solid;
    if is_win11 && PREFER_MICA_ON_WIN11 && try_mica(window) {
        backdrop = Backdrop::Mica;
    } else if build >= WIN10_ACRYLIC_BUILD && try_acrylic(window) {
        backdrop = Backdrop::Acrylic;
    } else if is_win11 && !PREFER_MICA_ON_WIN11 && try_mica(window) {
        backdrop = Backdrop::Mica;
    }

    let radius = if rounded {
        WIN11_NATIVE_RADIUS
    } else if backdrop == Backdrop::Solid {
        SOLID_RADIUS
    } else {
        // Эффект закрашивает весь прямоугольник, а система углы не скругляет — рисуем квадратное окно.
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
