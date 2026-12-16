//! Логирование в файл `logs/shadowcrack.log` (без внешних крейтов).
//!
//! - до `init` (и если файл не открылся) сообщения идут только в stderr;
//! - файл ротируется при запуске: больше 2 МБ → `shadowcrack.log.old` (старый `.old` заменяется);
//! - паники тоже попадают в лог;
//! - время в UTC.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::date::civil_from_days;
use crate::error::AppResult;

const LOG_FILE: &str = "shadowcrack.log";
const LOG_FILE_OLD: &str = "shadowcrack.log.old";
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
/// Защита от гигантских сообщений (например, из фронта в цикле ошибок).
const MAX_MESSAGE_CHARS: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Level::Info => "INFO ",
            Level::Warn => "WARN ",
            Level::Error => "ERROR",
        }
    }
}

static LOG_HANDLE: OnceLock<Mutex<File>> = OnceLock::new();

/// Открывает файл лога в `dir` и ставит обработчик паник. Возвращает путь к файлу.
/// Ошибка здесь не должна мешать запуску приложения — вызывающий код её только логирует в stderr.
pub fn init(dir: &Path) -> AppResult<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(LOG_FILE);
    rotate_if_needed(dir, &path);

    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    // Повторный init просто оставляет первый файл.
    let _ = LOG_HANDLE.set(Mutex::new(file));

    install_panic_hook();
    info(format!(
        "=== ShadowCrack {} запущен, лог: {}",
        env!("CARGO_PKG_VERSION"),
        path.display()
    ));
    Ok(path)
}

fn rotate_if_needed(dir: &Path, path: &Path) {
    let too_big = fs::metadata(path)
        .map(|meta| meta.len() > MAX_LOG_BYTES)
        .unwrap_or(false);
    if !too_big {
        return;
    }
    let old = dir.join(LOG_FILE_OLD);
    // На Windows rename поверх существующего файла не работает — удаляем старый заранее.
    let _ = fs::remove_file(&old);
    if let Err(err) = fs::rename(path, &old) {
        eprintln!("Не удалось ротировать лог: {err}");
    }
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        error(format!("panic: {panic_info}"));
        previous(panic_info);
    }));
}

pub fn log(level: Level, message: impl AsRef<str>) {
    let text = message.as_ref();
    let text: String = if text.chars().count() > MAX_MESSAGE_CHARS {
        let mut cut: String = text.chars().take(MAX_MESSAGE_CHARS).collect();
        cut.push('…');
        cut
    } else {
        text.to_owned()
    };
    let line = format!("{} [{}] {}\n", timestamp_now(), level.label(), text);

    // В консоль (dev) пишем всегда; в release-сборке на Windows консоли нет — это безвредно.
    eprint!("{line}");

    if let Some(handle) = LOG_HANDLE.get() {
        // Отравленный мьютекс (паника в другом потоке во время записи) не должен глушить лог.
        let mut file = handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Err(err) = file.write_all(line.as_bytes()) {
            eprintln!("Не удалось записать в лог: {err}");
        }
    }
}

pub fn info(message: impl AsRef<str>) {
    log(Level::Info, message);
}

pub fn warn(message: impl AsRef<str>) {
    log(Level::Warn, message);
}

pub fn error(message: impl AsRef<str>) {
    log(Level::Error, message);
}

fn timestamp_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_timestamp(secs)
}

/// Unix-время → `YYYY-MM-DDTHH:MM:SSZ` (UTC), без chrono.
fn format_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Сообщения из React (ошибки интерфейса) попадают в тот же файл.
#[tauri::command]
pub fn log_frontend(level: String, message: String) {
    let level = match level.as_str() {
        "error" => Level::Error,
        "warn" => Level::Warn,
        _ => Level::Info,
    };
    log(level, format!("[ui] {message}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_timestamps() {
        assert_eq!(format_timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_timestamp(1_000_000_000), "2001-09-09T01:46:40Z");
        assert_eq!(format_timestamp(1_709_210_096), "2024-02-29T12:34:56Z");
        assert_eq!(format_timestamp(1_781_000_000), "2026-06-09T10:13:20Z");
        assert_eq!(format_timestamp(4_102_444_799), "2099-12-31T23:59:59Z");
    }
}
