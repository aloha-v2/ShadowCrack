//! Папка кэша `cache/` в app-data (T-1.6): индекс каталога, changelog, `.part` загрузок.
//! Всё, что в ней лежит, можно удалить в любой момент — оно скачивается заново; модули,
//! которые пишут в кэш, должны переживать пропажу своих файлов.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::logging;

/// Имя папки кэша внутри app-data.
pub const DIR_NAME: &str = "cache";

/// Состояние Tauri: путь к папке кэша.
pub struct CacheState(pub PathBuf);

/// Итог очистки.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ClearReport {
    /// Освобождено байт.
    pub freed_bytes: u64,
    /// Осталось байт — то, что удалить не удалось.
    pub remaining_bytes: u64,
    /// Сколько файлов и папок верхнего уровня не удалились целиком (файл занят другой
    /// программой, нет прав).
    pub failed: u32,
}

/// Папка кэша в `data_dir`; создаётся, если её нет. Не создалась — предупреждение в лог:
/// лаунчер работает и без неё.
pub fn open(data_dir: &Path) -> PathBuf {
    let dir = data_dir.join(DIR_NAME);
    if let Err(err) = fs::create_dir_all(&dir) {
        logging::warn(format!("Папка кэша {} недоступна: {err}", dir.display()));
    }
    dir
}

/// Размер содержимого папки в байтах. Нет папки — 0.
pub fn size(dir: &Path) -> AppResult<u64> {
    if !dir_exists(dir)? {
        return Ok(0);
    }
    Ok(tree_size(dir))
}

/// Удаляет всё содержимое папки, сама папка остаётся. Что удалить не удалось (файл занят),
/// пропускается с записью в лог и попадает в отчёт, остальное удаляется. Ссылки не
/// раскрываются: удаляется сама ссылка, а не то, на что она указывает.
pub fn clear(dir: &Path) -> AppResult<ClearReport> {
    if !dir_exists(dir)? {
        return Ok(ClearReport::default());
    }
    let before = tree_size(dir);
    let mut failed: u32 = 0;
    for entry in fs::read_dir(dir)? {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(err) => {
                logging::warn(format!(
                    "Кэш: не удалось прочитать {}: {err}",
                    dir.display()
                ));
                failed = failed.saturating_add(1);
                continue;
            }
        };
        match remove(&path) {
            Ok(()) => {}
            // Уже нет (удалено параллельно) — тот же итог, что и удаление.
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                logging::warn(format!("Кэш: не удалось удалить {}: {err}", path.display()));
                failed = failed.saturating_add(1);
            }
        }
    }
    // Освобождено — по разнице размеров: так верно и для папки, удалённой не целиком.
    let remaining = tree_size(dir);
    Ok(ClearReport {
        freed_bytes: before.saturating_sub(remaining),
        remaining_bytes: remaining,
        failed,
    })
}

/// `Ok(false)` — папки нет. Сама папка кэша может быть ссылкой (перенесена на другой диск) —
/// она раскрывается; ссылки внутри — нет.
fn dir_exists(dir: &Path) -> AppResult<bool> {
    match fs::metadata(dir) {
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(AppError::msg(format!("Кэш: {} — не папка", dir.display()))),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}

/// Размер дерева без раскрытия ссылок. Что не читается (исчезло во время обхода, нет доступа),
/// пропускается: размер кэша — справочная цифра. Обход без рекурсии — глубина не важна.
fn tree_size(root: &Path) -> u64 {
    let mut total: u64 = 0;
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            // Тип и размер записи каталога — без перехода по ссылке.
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                dirs.push(entry.path());
            } else if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

/// Удаляет файл, ссылку или папку целиком (`remove_dir_all` по ссылкам внутри не ходит).
fn remove(path: &Path) -> io::Result<()> {
    let file_type = fs::symlink_metadata(path)?.file_type();
    if file_type.is_dir() {
        return fs::remove_dir_all(path);
    }
    fs::remove_file(path).or_else(|err| {
        // Ссылка на папку на Windows удаляется как папка.
        if file_type.is_symlink() {
            fs::remove_dir(path)
        } else {
            Err(err)
        }
    })
}

/// Обход и удаление файлов — в пуле блокирующих задач: не занимают ни главный поток окна,
/// ни потоки асинхронного рантайма.
async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|err| AppError::msg(format!("Фоновая задача прервалась: {err}")))?
}

#[tauri::command]
pub async fn get_cache_size(state: State<'_, CacheState>) -> AppResult<u64> {
    let dir = state.0.clone();
    blocking(move || size(&dir)).await
}

#[tauri::command]
pub async fn clear_cache(state: State<'_, CacheState>) -> AppResult<ClearReport> {
    let dir = state.0.clone();
    let shown = dir.display().to_string();
    let result = blocking(move || clear(&dir)).await;
    match &result {
        Ok(report) if report.failed == 0 => logging::info(format!(
            "Кэш {shown} очищен: освобождено {} байт",
            report.freed_bytes
        )),
        Ok(report) => logging::warn(format!(
            "Кэш {shown} очищен частично: освобождено {} байт, осталось {} байт, не удалено: {}",
            report.freed_bytes, report.remaining_bytes, report.failed
        )),
        Err(err) => logging::error(format!("Не удалось очистить кэш {shown}: {err}")),
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn write(path: &Path, len: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![7u8; len]).unwrap();
    }

    #[test]
    fn open_creates_dir_once() {
        let tmp = TestDir::new("cache-open");
        let dir = open(tmp.path());
        assert_eq!(dir, tmp.path().join(DIR_NAME));
        assert!(dir.is_dir());
        write(&dir.join("index.json"), 3);
        // Повторное открытие ничего не трогает.
        assert_eq!(open(tmp.path()), dir);
        assert_eq!(fs::read(dir.join("index.json")).unwrap().len(), 3);
    }

    #[test]
    fn size_of_missing_dir_is_zero() {
        let tmp = TestDir::new("cache-size-missing");
        assert_eq!(size(&tmp.path().join(DIR_NAME)).unwrap(), 0);
    }

    #[test]
    fn size_counts_nested_files() {
        let tmp = TestDir::new("cache-size-nested");
        let dir = open(tmp.path());
        assert_eq!(size(&dir).unwrap(), 0);
        write(&dir.join("index.json"), 100);
        write(&dir.join("changelog").join("0.1.0.md"), 20);
        write(&dir.join("a").join("b").join("game.7z.001.part"), 3);
        fs::create_dir_all(dir.join("empty")).unwrap();
        assert_eq!(size(&dir).unwrap(), 123);
    }

    #[test]
    fn clear_removes_contents_and_keeps_dir() {
        let tmp = TestDir::new("cache-clear");
        let dir = open(tmp.path());
        write(&dir.join("index.json"), 100);
        write(&dir.join("changelog").join("0.1.0.md"), 20);
        write(&dir.join("a").join("b").join("game.7z.001.part"), 3);
        fs::create_dir_all(dir.join("empty")).unwrap();
        // Рядом с кэшем — то, что очистка трогать не должна.
        write(&tmp.path().join("settings.json"), 9);

        let report = clear(&dir).unwrap();
        assert_eq!(
            report,
            ClearReport {
                freed_bytes: 123,
                remaining_bytes: 0,
                failed: 0
            }
        );
        assert!(dir.is_dir());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(fs::read(tmp.path().join("settings.json")).unwrap().len(), 9);

        // Повторная очистка уже пустой папки.
        assert_eq!(clear(&dir).unwrap(), ClearReport::default());
    }

    #[test]
    fn clear_missing_dir_does_nothing() {
        let tmp = TestDir::new("cache-clear-missing");
        let dir = tmp.path().join(DIR_NAME);
        assert_eq!(clear(&dir).unwrap(), ClearReport::default());
        assert!(!dir.exists());
    }

    #[test]
    fn file_in_place_of_dir_is_error_and_kept() {
        let tmp = TestDir::new("cache-not-dir");
        let path = tmp.path().join(DIR_NAME);
        write(&path, 5);
        let err = size(&path).unwrap_err().to_string();
        assert!(err.contains("не папка"), "{err}");
        assert!(clear(&path).is_err());
        assert_eq!(fs::read(&path).unwrap().len(), 5);
    }

    /// Ссылка на папку вне кэша. На Windows без режима разработчика ссылку создать нельзя, а wine
    /// отвечает «готово», ничего не создав — тогда `false`, и тест пропускается.
    fn dir_link(target: &Path, link: &Path) -> bool {
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(target, link);
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_dir(target, link);
        let made = made
            .and_then(|()| fs::symlink_metadata(link))
            .map(|meta| meta.is_symlink());
        match made {
            Ok(true) => true,
            Ok(false) => {
                eprintln!("ссылка создалась не ссылкой — проверка ссылок пропущена");
                false
            }
            Err(err) => {
                eprintln!("ссылка не создана ({err}) — проверка ссылок пропущена");
                false
            }
        }
    }

    #[test]
    fn clear_removes_link_but_not_its_target() {
        let tmp = TestDir::new("cache-link");
        let dir = open(tmp.path());
        let outside = tmp.path().join("outside");
        write(&outside.join("keep.bin"), 50);
        write(&dir.join("index.json"), 10);
        if !dir_link(&outside, &dir.join("link")) {
            return;
        }
        // В размер идёт сама ссылка, а не 50 байт за ней.
        let link_len = fs::symlink_metadata(dir.join("link")).unwrap().len();
        assert_eq!(size(&dir).unwrap(), 10 + link_len);

        let report = clear(&dir).unwrap();
        assert_eq!(report.failed, 0);
        assert_eq!(report.remaining_bytes, 0);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(fs::read(outside.join("keep.bin")).unwrap().len(), 50);
    }

    /// Файл, который держит другая программа (открыт без общего доступа), пропускается,
    /// остальное удаляется.
    #[cfg(windows)]
    #[test]
    fn clear_skips_locked_files() {
        use std::os::windows::fs::OpenOptionsExt;

        let tmp = TestDir::new("cache-locked");
        let dir = open(tmp.path());
        write(&dir.join("index.json"), 10);
        write(&dir.join("busy.part"), 30);
        write(&dir.join("sub").join("busy.part"), 40);
        write(&dir.join("sub").join("free.md"), 5);
        let lock = |path: PathBuf| {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(path)
                .unwrap()
        };
        let held_top = lock(dir.join("busy.part"));
        let held_sub = lock(dir.join("sub").join("busy.part"));

        let report = clear(&dir).unwrap();
        assert_eq!(report.failed, 2, "{report:?}");
        assert!(!dir.join("index.json").exists());
        assert!(dir.join("busy.part").exists());
        assert!(dir.join("sub").join("busy.part").exists());
        // Что осталось от папки `sub`, зависит от порядка обхода; отчёт сходится с диском.
        assert!(report.remaining_bytes >= 70, "{report:?}");
        assert_eq!(report.freed_bytes + report.remaining_bytes, 85);
        assert_eq!(size(&dir).unwrap(), report.remaining_bytes);

        // Программа отпустила файлы — вторая очистка удаляет всё.
        drop(held_top);
        drop(held_sub);
        let again = clear(&dir).unwrap();
        assert_eq!(again.failed, 0);
        assert_eq!(again.freed_bytes, report.remaining_bytes);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    }
}
