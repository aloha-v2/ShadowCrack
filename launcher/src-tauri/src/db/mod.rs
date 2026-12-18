//! SQLite (раздел 6 README): файл `sc.db` в app-data, миграции схемы, таблицы библиотеки,
//! истории запусков, коллекций, очереди загрузок и служебных ключей.
//!
//! Версия схемы хранится в самой базе (`PRAGMA user_version`). Шаг миграции выполняется
//! в одной транзакции вместе с повышением версии: он применяется целиком или не применяется вовсе.

use std::ffi::{c_int, OsString};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rusqlite::{ffi, Connection, ErrorCode};

use crate::error::{AppError, AppResult};
use crate::logging;

/// Имя файла базы в app-data.
pub const FILE_NAME: &str = "sc.db";

/// Сколько ждать, пока база занята другой записью, прежде чем вернуть ошибку.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// С этих 16 байт начинается любой файл базы SQLite.
const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// Шаги миграции по порядку: шаг с индексом `i` переводит схему с версии `i` на `i + 1`,
/// так что текущая версия схемы — `MIGRATIONS.len()`. Выпущенный шаг больше не меняется:
/// изменение схемы — новый шаг в конце списка.
const MIGRATIONS: &[&str] = &[SCHEMA_V1];

/// Версия 1 — таблицы из README. `game_id` и `installed_games.id` — `id` из `game.json`.
/// Время — текст UTC `YYYY-MM-DDTHH:MM:SSZ`: такие строки сравниваются и сортируются как время.
/// Таблицы STRICT: значение не того типа отклоняется, а не сохраняется как есть.
/// У `play_sessions` и `collection_games` нет внешнего ключа на `installed_games`:
/// история запусков переживает удаление игры, а в коллекции («На потом») может лежать
/// и не установленная игра.
const SCHEMA_V1: &str = "
CREATE TABLE installed_games (
    id             TEXT PRIMARY KEY NOT NULL,
    dir            TEXT NOT NULL,
    name           TEXT NOT NULL,
    version        TEXT,
    install_path   TEXT NOT NULL,
    size_bytes     INTEGER NOT NULL DEFAULT 0 CHECK (size_bytes >= 0),
    installed_at   TEXT NOT NULL,
    last_played_at TEXT
) STRICT;

CREATE TABLE play_sessions (
    id         INTEGER PRIMARY KEY,
    game_id    TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at   TEXT,
    CHECK (ended_at IS NULL OR ended_at >= started_at)
) STRICT;
CREATE INDEX play_sessions_by_game ON play_sessions (game_id, started_at);
CREATE INDEX play_sessions_by_start ON play_sessions (started_at);

CREATE TABLE collections (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE CHECK (length(trim(name)) > 0)
) STRICT;

CREATE TABLE collection_games (
    collection_id INTEGER NOT NULL REFERENCES collections (id) ON DELETE CASCADE,
    game_id       TEXT NOT NULL,
    PRIMARY KEY (collection_id, game_id)
) STRICT;
CREATE INDEX collection_games_by_game ON collection_games (game_id);

CREATE TABLE downloads (
    id          INTEGER PRIMARY KEY,
    game_id     TEXT NOT NULL,
    state       TEXT NOT NULL,
    position    INTEGER NOT NULL,
    bytes_done  INTEGER NOT NULL DEFAULT 0 CHECK (bytes_done >= 0),
    bytes_total INTEGER CHECK (bytes_total IS NULL OR bytes_total >= 0)
) STRICT;

CREATE TABLE kv (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;
";

/// Открытая база. Команды получают её через `DbState`.
#[allow(dead_code)] // соединение читают команды каталога, загрузок, библиотеки и статистики (фазы 2–6)
pub struct Db {
    conn: Connection,
    /// Файл базы; `None` — временная база в памяти: файл открыть не удалось,
    /// данные этого запуска не сохранятся.
    path: Option<PathBuf>,
}

/// База в состоянии приложения (`app.manage`). `None` — базы нет совсем (см. `Db::open`).
#[allow(dead_code)] // читают команды каталога, загрузок, библиотеки и статистики (фазы 2–6)
pub struct DbState(pub Mutex<Option<Db>>);

impl Db {
    /// Открывает `sc.db` в папке `dir` (папка и файл создаются при необходимости), проверяет
    /// заголовок файла и целостность базы и доводит схему до текущей версии. Приложение
    /// запускается в любом случае: повреждённый файл переносится в `sc.db.broken` и создаётся
    /// новый, а если файл не открывается вовсе — работаем с временной базой в памяти.
    /// Всё это пишется в лог.
    /// `None` — только если не удалось создать даже базу в памяти.
    pub fn open(dir: &Path) -> Option<Db> {
        let path = dir.join(FILE_NAME);
        let opened = match open_file(&path) {
            Err(err) if is_corrupt(&err) => {
                logging::warn(format!(
                    "База {} повреждена ({err}) — файл переносится в {FILE_NAME}.broken, создаётся новая",
                    path.display()
                ));
                set_aside(&path).and_then(|()| open_file(&path))
            }
            other => other,
        };
        let err = match opened {
            Ok(db) => return Some(db),
            Err(err) => err,
        };
        logging::error(format!(
            "База {} недоступна: {err}. Используется временная база в памяти — данные этого запуска не сохранятся",
            path.display()
        ));
        match open_memory() {
            Ok(db) => Some(db),
            Err(err) => {
                logging::error(format!(
                    "Не удалось создать даже временную базу в памяти: {err}"
                ));
                None
            }
        }
    }

    /// Закрывает базу. Закрытие последнего соединения переносит журнал `-wal` в сам `sc.db`
    /// и удаляет журнал; без этого всё записанное за время работы осталось бы только в журнале.
    pub fn close(self) {
        let name = self.name();
        match self.conn.close() {
            Ok(()) => logging::info(format!("База {name} закрыта")),
            Err((_conn, err)) => logging::warn(format!(
                "База {name} закрыта с ошибкой: {err}. Журнал -wal остался и будет применён при следующем запуске"
            )),
        }
    }

    /// Как база называется в логе: путь к файлу или «в памяти».
    fn name(&self) -> String {
        match &self.path {
            Some(path) => path.display().to_string(),
            None => "в памяти".to_owned(),
        }
    }
}

impl DbState {
    /// Закрывает базу при выходе из лаунчера (`RunEvent::Exit`). Tauri завершает процесс,
    /// не удаляя состояние приложения, поэтому без явного закрытия соединение не закрывается
    /// никогда и данные так и остаются в `sc.db-wal`. После вызова базы в состоянии нет.
    pub fn close(&self) {
        let db = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(db) = db {
            db.close();
        }
    }
}

fn open_file(path: &Path) -> AppResult<Db> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    check_header(path)?;
    let mut conn = Connection::open(path)?;
    configure(&conn, true)?;
    check_integrity(&conn)?;
    let migrated = migrate(&mut conn, MIGRATIONS)?;
    report(&conn, &path.display().to_string(), migrated)?;
    Ok(Db {
        conn,
        path: Some(path.to_path_buf()),
    })
}

/// Проверяет заголовок самого файла базы до того, как его откроет SQLite. Если рядом остался
/// журнал `-wal` (лаунчер завершился, не закрыв базу), SQLite берёт первую страницу из журнала
/// и не замечает, что сам `sc.db` испорчен, — поэтому заголовок читается здесь напрямую.
/// Файла нет или он пустой — это новая база, не ошибка.
fn check_header(path: &Path) -> AppResult<()> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.into()),
    };
    let mut header = Vec::with_capacity(SQLITE_HEADER.len());
    file.take(SQLITE_HEADER.len() as u64)
        .read_to_end(&mut header)?;
    if header.is_empty() || header == SQLITE_HEADER {
        Ok(())
    } else {
        Err(sqlite_error(
            ffi::SQLITE_NOTADB,
            "файл не начинается с заголовка SQLite",
        ))
    }
}

/// Проверка структуры базы (`quick_check`: все страницы и записи, без сверки индексов
/// с таблицами). Ловит порчу внутри файла: версия схемы лежит в заголовке, и без этой проверки
/// база с испорченными страницами открывалась бы «без ошибок». База лаунчера маленькая —
/// проверка занимает миллисекунды.
fn check_integrity(conn: &Connection) -> AppResult<()> {
    let first: String = conn.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if first == "ok" {
        Ok(())
    } else {
        Err(sqlite_error(
            ffi::SQLITE_CORRUPT,
            format!("проверка целостности не пройдена: {first}"),
        ))
    }
}

/// Ошибка с кодом SQLite: по коду `is_corrupt` отличает повреждённую базу от остальных ошибок.
fn sqlite_error(code: c_int, message: impl Into<String>) -> AppError {
    AppError::Db(rusqlite::Error::SqliteFailure(
        ffi::Error::new(code),
        Some(message.into()),
    ))
}

fn open_memory() -> AppResult<Db> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn, false)?;
    let migrated = migrate(&mut conn, MIGRATIONS)?;
    report(&conn, "в памяти", migrated)?;
    Ok(Db { conn, path: None })
}

fn configure(conn: &Connection, on_disk: bool) -> rusqlite::Result<()> {
    conn.busy_timeout(BUSY_TIMEOUT)?;
    // В SQLite внешние ключи выключены по умолчанию и включаются для каждого соединения.
    conn.pragma_update(None, "foreign_keys", true)?;
    if on_disk {
        // WAL: чтение не ждёт записи; с synchronous=NORMAL при сбое питания может пропасть
        // последняя транзакция, но файл не портится.
        let mode: String =
            conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            logging::warn(format!(
                "Режим журнала WAL недоступен, база работает в режиме {mode}"
            ));
        }
        conn.pragma_update(None, "synchronous", "NORMAL")?;
    }
    Ok(())
}

/// Чем закончилась миграция.
#[derive(Debug, PartialEq, Eq)]
enum Migrated {
    /// Схема уже текущей версии.
    UpToDate(i64),
    /// Применены шаги с версии `from` до `to`; `from == 0` — база только что создана.
    Applied { from: i64, to: i64 },
    /// Версия незнакома этой версии лаунчера (база от более новой версии или чужая):
    /// схема не тронута.
    Unknown(i64),
}

/// Доводит схему до версии `migrations.len()`, применяя недостающие шаги по порядку.
fn migrate(conn: &mut Connection, migrations: &[&str]) -> rusqlite::Result<Migrated> {
    let known = migrations.len() as i64;
    let current: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if !(0..=known).contains(&current) {
        return Ok(Migrated::Unknown(current));
    }
    if current == known {
        return Ok(Migrated::UpToDate(current));
    }
    for (version, step) in (current..).zip(&migrations[current as usize..]) {
        let tx = conn.transaction()?;
        let applied = tx
            .execute_batch(step)
            .and_then(|()| tx.pragma_update(None, "user_version", version + 1));
        if let Err(err) = applied {
            logging::error(format!(
                "Шаг миграции базы {version} → {} не выполнен, изменения шага отменены: {err}",
                version + 1
            ));
            return Err(err); // транзакция откатывается при выходе
        }
        tx.commit()?;
    }
    Ok(Migrated::Applied {
        from: current,
        to: known,
    })
}

/// Пишет в лог, чем закончилось открытие. Базу незнакомой версии закрывает от записи:
/// как и `settings.json` от более новой версии, её можно читать, но нельзя портить.
fn report(conn: &Connection, name: &str, migrated: Migrated) -> rusqlite::Result<()> {
    match migrated {
        Migrated::Applied { from: 0, to } => {
            logging::info(format!("База {name} создана: версия схемы {to}"));
        }
        Migrated::Applied { from, to } => {
            logging::info(format!("База {name} обновлена: версия схемы {from} → {to}"));
        }
        Migrated::UpToDate(version) => {
            logging::info(format!("База {name} открыта: версия схемы {version}"));
        }
        Migrated::Unknown(version) => {
            conn.pragma_update(None, "query_only", true)?;
            logging::warn(format!(
                "База {name}: версия схемы {version} незнакома этой версии лаунчера (знает до {}) — база открыта только для чтения",
                MIGRATIONS.len()
            ));
        }
    }
    Ok(())
}

/// Файл не база SQLite или база повреждена — такой файл можно отложить и создать новый.
/// Остальные ошибки (нет доступа, диск, занятый файл) так не лечатся.
fn is_corrupt(err: &AppError) -> bool {
    match err {
        AppError::Db(err) => matches!(
            err.sqlite_error_code(),
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
        ),
        _ => false,
    }
}

/// Переносит повреждённую базу в `sc.db.broken` вместе с журналами (`-wal`, `-shm`):
/// новая база не должна подхватить журнал старой. Журналы переносятся первыми — если
/// перенос не удался, основной файл остаётся на месте и новая база не создаётся.
fn set_aside(path: &Path) -> AppResult<()> {
    for suffix in ["-wal", "-shm", ""] {
        let from = with_suffix(path, suffix);
        let to = with_suffix(path, &format!(".broken{suffix}"));
        match fs::rename(&from, &to) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound && !suffix.is_empty() => {
                // Журнала нет — убираем оставшийся от прошлой поломки, чтобы рядом
                // с `sc.db.broken` не лежал журнал другой базы.
                if let Err(err) = fs::remove_file(&to) {
                    if err.kind() != io::ErrorKind::NotFound {
                        logging::warn(format!("Не удалось удалить старый {}: {err}", to.display()));
                    }
                }
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

/// `sc.db` + `-wal` → `sc.db-wal`.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    const TABLES: [&str; 6] = [
        "collection_games",
        "collections",
        "downloads",
        "installed_games",
        "kv",
        "play_sessions",
    ];

    fn user_version(conn: &Connection) -> i64 {
        conn.query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap()
    }

    fn pragma_text(conn: &Connection, name: &str) -> String {
        conn.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .unwrap()
    }

    fn pragma_int(conn: &Connection, name: &str) -> i64 {
        conn.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .unwrap()
    }

    fn tables(conn: &Connection) -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        let names = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<String>>>()
            .unwrap();
        names
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    #[test]
    fn first_open_creates_file_with_all_tables() {
        let dir = TestDir::new("db-first-open");
        let db = Db::open(dir.path()).expect("база открыта");
        let path = dir.path().join(FILE_NAME);
        assert_eq!(db.path.as_deref(), Some(path.as_path()));
        assert!(path.is_file());
        assert_eq!(user_version(&db.conn), MIGRATIONS.len() as i64);
        assert_eq!(tables(&db.conn), TABLES);
        assert_eq!(pragma_text(&db.conn, "journal_mode"), "wal");
        assert_eq!(pragma_int(&db.conn, "foreign_keys"), 1);
        assert_eq!(pragma_int(&db.conn, "synchronous"), 1); // NORMAL
        assert_eq!(pragma_int(&db.conn, "query_only"), 0);
    }

    #[test]
    fn missing_folder_is_created() {
        let dir = TestDir::new("db-missing-folder");
        let nested = dir.path().join("a").join("b");
        let db = Db::open(&nested).expect("база открыта");
        assert!(db.path.is_some());
        assert!(nested.join(FILE_NAME).is_file());
    }

    #[test]
    fn reopening_keeps_data_and_does_not_migrate_again() {
        let dir = TestDir::new("db-reopen");
        {
            let db = Db::open(dir.path()).expect("база открыта");
            db.conn
                .execute(
                    "INSERT INTO kv (key, value) VALUES ('index_etag', 'abc')",
                    [],
                )
                .unwrap();
        }
        let db = Db::open(dir.path()).expect("база открыта");
        // Повторный шаг 1 упал бы на «table already exists», и база оказалась бы в памяти.
        assert!(db.path.is_some());
        assert_eq!(user_version(&db.conn), MIGRATIONS.len() as i64);
        let value: String = db
            .conn
            .query_row("SELECT value FROM kv WHERE key = 'index_etag'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(value, "abc");
    }

    #[test]
    fn migrations_run_in_order_and_only_once() {
        let mut conn = Connection::open_in_memory().unwrap();
        let two = ["CREATE TABLE t (x INTEGER)", "INSERT INTO t VALUES (1)"];
        assert_eq!(
            migrate(&mut conn, &two).unwrap(),
            Migrated::Applied { from: 0, to: 2 }
        );
        assert_eq!(migrate(&mut conn, &two).unwrap(), Migrated::UpToDate(2));
        // Новая версия лаунчера добавила шаг — применяется только он.
        let three = [two[0], two[1], "INSERT INTO t VALUES (2)"];
        assert_eq!(
            migrate(&mut conn, &three).unwrap(),
            Migrated::Applied { from: 2, to: 3 }
        );
        assert_eq!(count(&conn, "t"), 2);
        assert_eq!(user_version(&conn), 3);
    }

    #[test]
    fn failed_step_is_rolled_back_entirely() {
        let mut conn = Connection::open_in_memory().unwrap();
        let broken = [
            "CREATE TABLE a (x INTEGER)",
            "CREATE TABLE b (y INTEGER); INSERT INTO missing VALUES (1)",
        ];
        assert!(migrate(&mut conn, &broken).is_err());
        // Шаг 1 остался, от шага 2 не осталось ни таблицы `b`, ни версии.
        assert_eq!(user_version(&conn), 1);
        assert_eq!(tables(&conn), ["a"]);
        let fixed = [broken[0], "CREATE TABLE b (y INTEGER)"];
        assert_eq!(
            migrate(&mut conn, &fixed).unwrap(),
            Migrated::Applied { from: 1, to: 2 }
        );
    }

    #[test]
    fn unknown_version_is_left_untouched_and_read_only() {
        for version in [MIGRATIONS.len() as i64 + 1, -1] {
            let dir = TestDir::new(&format!("db-unknown-{version}"));
            {
                let db = Db::open(dir.path()).expect("база открыта");
                db.conn
                    .execute("INSERT INTO kv (key, value) VALUES ('k', 'v')", [])
                    .unwrap();
                db.conn
                    .pragma_update(None, "user_version", version)
                    .unwrap();
            }
            let db = Db::open(dir.path()).expect("база открыта");
            assert!(db.path.is_some(), "версия {version}");
            assert_eq!(user_version(&db.conn), version);
            assert_eq!(
                count(&db.conn, "kv"),
                1,
                "версия {version}: чтение работает"
            );
            assert!(
                db.conn
                    .execute("INSERT INTO kv (key, value) VALUES ('k2', 'v')", [])
                    .is_err(),
                "версия {version}: запись запрещена"
            );
        }
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", 7).unwrap();
        assert_eq!(
            migrate(&mut conn, MIGRATIONS).unwrap(),
            Migrated::Unknown(7)
        );
        assert!(tables(&conn).is_empty());
    }

    #[test]
    fn corrupt_file_is_set_aside_and_replaced() {
        // Длинный текст, короткий текст, почти заголовок SQLite.
        let variants = [
            "это не база данных\n".repeat(200),
            "абв".to_owned(),
            "SQLite format 2\0".to_owned(),
        ];
        for (i, garbage) in variants.iter().enumerate() {
            let dir = TestDir::new(&format!("db-corrupt-{i}"));
            let path = dir.path().join(FILE_NAME);
            fs::write(&path, garbage).unwrap();

            let db = Db::open(dir.path()).expect("база открыта");
            assert_eq!(db.path.as_deref(), Some(path.as_path()), "вариант {i}");
            assert_eq!(tables(&db.conn), TABLES, "вариант {i}");
            assert_eq!(
                &fs::read_to_string(with_suffix(&path, ".broken")).unwrap(),
                garbage,
                "вариант {i}"
            );
            drop(db);
            // Новая база — настоящая: следующий запуск открывает её без приключений.
            let db = Db::open(dir.path()).expect("база открыта");
            assert!(db.path.is_some(), "вариант {i}");
            assert_eq!(
                &fs::read_to_string(with_suffix(&path, ".broken")).unwrap(),
                garbage,
                "вариант {i}"
            );
        }
    }

    /// Проверка T-1.4 на Windows: лаунчер закрылся, не закрыв базу (так было до `DbState::close`,
    /// так бывает и при снятии процесса), все данные остались в `sc.db-wal`, а `sc.db` затёрли
    /// текстом. SQLite читает первую страницу из журнала и открыл бы такую базу «без ошибок».
    #[test]
    fn garbage_file_with_leftover_wal_is_set_aside() {
        let live = TestDir::new("db-wal-live");
        let crashed = TestDir::new("db-wal-crashed");
        let db = Db::open(live.path()).expect("база открыта");
        db.conn
            .execute("INSERT INTO kv (key, value) VALUES ('k', 'v')", [])
            .unwrap();
        // Копия файлов открытой базы — то, что остаётся на диске после аварийного выхода.
        for name in [FILE_NAME, "sc.db-wal"] {
            fs::copy(live.path().join(name), crashed.path().join(name)).unwrap();
        }
        let path = crashed.path().join(FILE_NAME);
        let garbage = "фывапролд random text";
        fs::write(&path, garbage).unwrap();

        let db = Db::open(crashed.path()).expect("база открыта");
        assert_eq!(db.path.as_deref(), Some(path.as_path()));
        assert_eq!(tables(&db.conn), TABLES);
        assert_eq!(
            count(&db.conn, "kv"),
            0,
            "база новая, а не собранная из журнала"
        );
        assert_eq!(
            fs::read_to_string(with_suffix(&path, ".broken")).unwrap(),
            garbage
        );
        // Журнал старой базы отложен вместе с ней: данные можно достать вручную.
        assert!(with_suffix(&path, ".broken-wal").is_file());
    }

    #[test]
    fn damaged_page_is_set_aside() {
        let dir = TestDir::new("db-damaged-page");
        let path = dir.path().join(FILE_NAME);
        {
            let db = Db::open(dir.path()).expect("база открыта");
            for i in 0..200 {
                db.conn
                    .execute(
                        "INSERT INTO kv (key, value) VALUES (?1, ?2)",
                        (format!("key-{i}"), "x".repeat(100)),
                    )
                    .unwrap();
            }
            db.close();
        }
        // Заголовок и версия схемы целы, испорчена последняя страница с данными.
        let mut bytes = fs::read(&path).unwrap();
        let page = 4096;
        assert!(bytes.len() >= 3 * page, "данные заняли несколько страниц");
        let last = bytes.len() - page;
        bytes[last..].fill(0xAB);
        fs::write(&path, &bytes).unwrap();

        let db = Db::open(dir.path()).expect("база открыта");
        assert_eq!(db.path.as_deref(), Some(path.as_path()));
        assert_eq!(count(&db.conn, "kv"), 0);
        assert_eq!(fs::read(with_suffix(&path, ".broken")).unwrap(), bytes);
    }

    #[test]
    fn empty_file_is_a_new_database() {
        let dir = TestDir::new("db-empty-file");
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, "").unwrap();
        let db = Db::open(dir.path()).expect("база открыта");
        assert_eq!(db.path.as_deref(), Some(path.as_path()));
        assert_eq!(tables(&db.conn), TABLES);
        assert!(!with_suffix(&path, ".broken").exists());
    }

    #[test]
    fn close_moves_journal_into_main_file() {
        let dir = TestDir::new("db-close");
        let copy = TestDir::new("db-close-copy");
        let path = dir.path().join(FILE_NAME);
        let db = Db::open(dir.path()).expect("база открыта");
        db.conn
            .execute("INSERT INTO kv (key, value) VALUES ('k', 'v')", [])
            .unwrap();
        assert!(with_suffix(&path, "-wal").is_file());
        db.close();
        assert!(!with_suffix(&path, "-wal").exists());
        // Всё записанное — в самом `sc.db`: его одного достаточно.
        fs::copy(&path, copy.path().join(FILE_NAME)).unwrap();
        let db = Db::open(copy.path()).expect("база открыта");
        assert_eq!(count(&db.conn, "kv"), 1);
        assert!(!copy.path().join("sc.db.broken").exists());
    }

    #[test]
    fn state_close_takes_database_out() {
        let dir = TestDir::new("db-state-close");
        let state = DbState(Mutex::new(Db::open(dir.path())));
        state.close();
        assert!(state.0.lock().unwrap().is_none());
        assert!(!dir.path().join("sc.db-wal").exists());
        state.close(); // второй вызов ничего не делает
    }

    #[test]
    fn set_aside_moves_journals_and_drops_stale_ones() {
        // SQLite сам удаляет журнал нечитаемой базы, когда закрывает соединение, но
        // не всегда (например, если файл занят), поэтому перенос журналов проверяем отдельно.
        let dir = TestDir::new("db-set-aside");
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, "база").unwrap();
        fs::write(with_suffix(&path, "-wal"), "журнал").unwrap();
        // Остался от прошлой поломки: своего `-shm` в этот раз нет, старый не нужен.
        fs::write(with_suffix(&path, ".broken-shm"), "старый").unwrap();
        // Прошлая копия заменяется новой.
        fs::write(with_suffix(&path, ".broken"), "прошлая").unwrap();

        set_aside(&path).unwrap();
        assert!(!path.exists());
        assert!(!with_suffix(&path, "-wal").exists());
        assert_eq!(
            fs::read_to_string(with_suffix(&path, ".broken")).unwrap(),
            "база"
        );
        assert_eq!(
            fs::read_to_string(with_suffix(&path, ".broken-wal")).unwrap(),
            "журнал"
        );
        assert!(!with_suffix(&path, ".broken-shm").exists());
    }

    #[test]
    fn unopenable_file_falls_back_to_memory() {
        let dir = TestDir::new("db-unopenable");
        let path = dir.path().join(FILE_NAME);
        fs::create_dir(&path).unwrap();
        let db = Db::open(dir.path()).expect("временная база");
        assert_eq!(db.path, None);
        assert_eq!(tables(&db.conn), TABLES);
        // Это не повреждённая база, а что-то непонятное — не трогаем.
        assert!(path.is_dir());
        assert!(!with_suffix(&path, ".broken").exists());
    }

    #[test]
    fn foreign_keys_are_enforced_and_cascade() {
        let db = open_memory().unwrap();
        let conn = &db.conn;
        conn.execute(
            "INSERT INTO collections (id, name) VALUES (1, 'Хорроры')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO collection_games (collection_id, game_id) VALUES (1, 'my-game_01')",
            [],
        )
        .unwrap();
        assert!(conn
            .execute(
                "INSERT INTO collection_games (collection_id, game_id) VALUES (2, 'my-game_01')",
                [],
            )
            .is_err());
        conn.execute("DELETE FROM collections WHERE id = 1", [])
            .unwrap();
        assert_eq!(count(conn, "collection_games"), 0);
    }

    #[test]
    fn constraints_reject_bad_rows() {
        let db = open_memory().unwrap();
        let bad = [
            // STRICT: текст в INTEGER-колонке
            "INSERT INTO installed_games (id, dir, name, install_path, size_bytes, installed_at) VALUES ('g', 'g', 'G', 'C:\\Games\\G', 'много', '2026-12-12T10:00:00Z')",
            "INSERT INTO installed_games (id, dir, name, install_path, size_bytes, installed_at) VALUES ('g', 'g', 'G', 'C:\\Games\\G', -1, '2026-12-12T10:00:00Z')",
            "INSERT INTO installed_games (id, dir, name, install_path, installed_at) VALUES ('g', 'g', 'G', NULL, '2026-12-12T10:00:00Z')",
            "INSERT INTO play_sessions (game_id, started_at, ended_at) VALUES ('g', '2026-12-12T10:00:00Z', '2026-12-12T09:00:00Z')",
            "INSERT INTO collections (name) VALUES ('   ')",
            "INSERT INTO downloads (game_id, state, position, bytes_done) VALUES ('g', 'queued', 0, -5)",
            "INSERT INTO downloads (game_id, state, position, bytes_total) VALUES ('g', 'queued', 0, -1)",
        ];
        for sql in bad {
            assert!(
                db.conn.execute(sql, []).is_err(),
                "должно отклоняться: {sql}"
            );
        }
        // Правильные строки проходят — значит, выше отклоняли именно ограничения.
        let good = [
            "INSERT INTO installed_games (id, dir, name, install_path, size_bytes, installed_at) VALUES ('g', 'g', 'G', 'C:\\Games\\G', 1024, '2026-12-12T10:00:00Z')",
            "INSERT INTO play_sessions (game_id, started_at, ended_at) VALUES ('g', '2026-12-12T10:00:00Z', '2026-12-12T11:00:00Z')",
            "INSERT INTO play_sessions (game_id, started_at) VALUES ('g', '2026-12-12T12:00:00Z')",
            "INSERT INTO collections (name) VALUES ('На потом')",
            "INSERT INTO downloads (game_id, state, position) VALUES ('g', 'queued', 0)",
        ];
        for sql in good {
            db.conn
                .execute(sql, [])
                .unwrap_or_else(|err| panic!("{sql}: {err}"));
        }
        assert!(db
            .conn
            .execute("INSERT INTO collections (name) VALUES ('На потом')", [])
            .is_err());
    }
}
