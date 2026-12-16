//! Настройки лаунчера (раздел 6 README): `settings.json` — чтение, атомарная запись,
//! значения по умолчанию и миграция версии схемы.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use tauri::State;

use crate::date;
use crate::error::{AppError, AppResult};
use crate::logging;

const FILE_NAME: &str = "settings.json";
/// Копия файла, который не удалось разобрать: исходник не теряется, настройки берутся по умолчанию.
const BROKEN_SUFFIX: &str = ".broken";
const TMP_SUFFIX: &str = ".tmp";

/// Версия схемы `settings.json`. При несовместимом изменении формата версия поднимается на 1,
/// а в [`MIGRATIONS`] добавляется шаг, который переводит файл прежней версии в новый формат.
pub const SCHEMA_VERSION: u32 = 1;

/// Один шаг миграции: доводит файл до следующей версии схемы.
type Migration = fn(&mut Value) -> AppResult<()>;

/// `MIGRATIONS[i]` переводит файл версии `i + 1` к версии `i + 2`. Схема 1 — первая, шагов пока нет.
const MIGRATIONS: &[Migration] = &[];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl fmt::Display for Theme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Ru,
    En,
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Language::Ru => "ru",
            Language::En => "en",
        })
    }
}

/// Все настройки лаунчера. Недостающие поля в файле получают значения по умолчанию,
/// неизвестные поля игнорируются.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct Settings {
    pub schema_version: u32,
    /// Папка установки игр.
    pub install_dir: PathBuf,
    pub theme: Theme,
    /// `None` — язык определяется по языку системы.
    pub language: Option<Language>,
    /// Лимит скорости загрузки, КБ/с. `None` — без лимита.
    pub speed_limit_kbps: Option<u32>,
    pub discord_presence: bool,
    pub autostart: bool,
    pub start_minimized: bool,
    /// Дата установки приложения, `YYYY-MM-DD` по местному времени. Пишется один раз — при первом
    /// запуске (или при первом запуске версии, которая знает это поле); изменить её патчем нельзя.
    pub install_date: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            // Нет поля версии — это самый первый формат.
            schema_version: 1,
            install_dir: PathBuf::new(),
            theme: Theme::Dark,
            language: None,
            speed_limit_kbps: None,
            discord_presence: true,
            autostart: false,
            start_minimized: false,
            install_date: None,
        }
    }
}

impl Settings {
    /// Проверяет то, что мог задать пользователь. В тексте ошибки — сообщение для пользователя.
    fn validate(&self) -> AppResult<()> {
        if !self.install_dir.is_absolute() {
            return Err(AppError::msg(format!(
                "Папка установки должна быть полным путём от корня диска, а не «{}»",
                self.install_dir.display()
            )));
        }
        Ok(())
    }
}

/// Папка установки по умолчанию: `%LOCALAPPDATA%\ShadowCrack\Games`.
fn default_install_dir(local_data_dir: &Path) -> PathBuf {
    local_data_dir.join("ShadowCrack").join("Games")
}

/// Приводит путь к системному виду: `/` в Windows-пути ломает запуск через оболочку и ярлыки.
fn native_path(path: &Path) -> PathBuf {
    match path.to_str() {
        Some(text) if text.contains('/') => {
            PathBuf::from(text.replace('/', std::path::MAIN_SEPARATOR_STR))
        }
        _ => path.to_path_buf(),
    }
}

/// Название языка для сообщений и лога.
fn language_label(language: Option<Language>) -> String {
    language.map_or_else(
        || "по языку системы".into(),
        |language| language.to_string(),
    )
}

/// Настройки для первого запуска.
pub fn defaults(local_data_dir: &Path) -> Settings {
    Settings {
        schema_version: SCHEMA_VERSION,
        install_dir: default_install_dir(local_data_dir),
        ..Settings::default()
    }
}

/// Настройки для файла, который создаётся заново: значения по умолчанию и дата установки.
fn installed_defaults(local_data_dir: &Path, install_date: &str) -> Settings {
    Settings {
        install_date: Some(install_date.to_owned()),
        ..defaults(local_data_dir)
    }
}

/// Дата установки из разобранного JSON, если она записана правильно: сохраняется,
/// даже когда остальной файл непригоден и настройки сбрасываются.
fn salvage_install_date(value: &Value) -> Option<String> {
    value
        .get("install_date")
        .and_then(Value::as_str)
        .filter(|text| date::is_valid_ymd(text))
        .map(str::to_owned)
}

/// Частичное изменение настроек: `None` — поле не меняется.
///
/// Поля, которые можно сбросить (`language`, `speed_limit_kbps`), имеют тип `Option<Option<_>>`:
/// JSON `null` даёт `Some(None)`, отсутствие поля — `None`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "snake_case")]
#[allow(clippy::option_option)]
pub struct SettingsPatch {
    install_dir: Option<PathBuf>,
    theme: Option<Theme>,
    #[serde(deserialize_with = "double_option")]
    language: Option<Option<Language>>,
    #[serde(deserialize_with = "double_option")]
    speed_limit_kbps: Option<Option<u32>>,
    discord_presence: Option<bool>,
    autostart: Option<bool>,
    start_minimized: Option<bool>,
}

/// Отличает `null` («сбросить») от отсутствующего поля («не менять»).
fn double_option<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    de: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(de).map(Some)
}

impl SettingsPatch {
    fn apply(self, settings: &mut Settings) {
        let SettingsPatch {
            install_dir,
            theme,
            language,
            speed_limit_kbps,
            discord_presence,
            autostart,
            start_minimized,
        } = self;

        if let Some(dir) = install_dir {
            settings.install_dir = native_path(&dir);
        }
        if let Some(theme) = theme {
            settings.theme = theme;
        }
        if let Some(language) = language {
            settings.language = language;
        }
        if let Some(limit) = speed_limit_kbps {
            // Ноль означает то же, что и отсутствие лимита.
            settings.speed_limit_kbps = match limit {
                Some(0) | None => None,
                Some(kbps) => Some(kbps),
            };
        }
        if let Some(value) = discord_presence {
            settings.discord_presence = value;
        }
        if let Some(value) = autostart {
            settings.autostart = value;
        }
        if let Some(value) = start_minimized {
            settings.start_minimized = value;
        }
    }

    /// Перечисляет изменённые поля — для лога.
    fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::new();

        if let Some(dir) = &self.install_dir {
            parts.push(format!("папка установки = {}", dir.display()));
        }
        if let Some(theme) = self.theme {
            parts.push(format!("тема = {theme}"));
        }
        if let Some(language) = self.language {
            parts.push(format!("язык = {}", language_label(language)));
        }
        if let Some(limit) = self.speed_limit_kbps {
            parts.push(format!(
                "лимит скорости = {}",
                limit.map_or_else(|| "нет".into(), |kbps| format!("{kbps} КБ/с"))
            ));
        }
        if let Some(value) = self.discord_presence {
            parts.push(format!("discord_presence = {value}"));
        }
        if let Some(value) = self.autostart {
            parts.push(format!("autostart = {value}"));
        }
        if let Some(value) = self.start_minimized {
            parts.push(format!("start_minimized = {value}"));
        }

        parts.join(", ")
    }
}

/// Применяет шаги миграции по порядку: `steps[i]` переводит версию `i + 1` к версии `i + 2`.
fn migrate(value: &mut Value, from: u32, to: u32, steps: &[Migration]) -> AppResult<()> {
    let mut version = from;
    while version < to {
        let step = steps.get(version as usize - 1).copied().ok_or_else(|| {
            AppError::msg(format!("нет шага миграции {version} → {}", version + 1))
        })?;
        step(value)
            .map_err(|err| AppError::msg(format!("миграция {version} → {}: {err}", version + 1)))?;
        version += 1;
    }
    Ok(())
}

/// Путь к файлу рядом с `path`: его имя плюс суффикс.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    path.with_file_name(name)
}

/// Записывает файл целиком и атомарно: сначала во временный файл рядом, затем переименованием поверх.
fn write_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let tmp = sibling(path, TMP_SUFFIX);

    let write = || -> AppResult<()> {
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, path)?;
        Ok(())
    };

    let result = write();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Настройки в памяти и файл, из которого они прочитаны.
pub struct SettingsStore {
    path: PathBuf,
    settings: Settings,
    /// `false`, когда файл перезаписывать нельзя: он новее, чем этот лаунчер, или не обновился миграцией.
    writable: bool,
}

impl SettingsStore {
    /// Открывает настройки в `dir`; файла нет — создаёт его со значениями по умолчанию.
    ///
    /// Не завершается ошибкой: если файл не прочитан или не разобран, настройки берутся по умолчанию,
    /// а что случилось — пишется в лог. Если дата установки ещё не записана, записывает сегодняшнюю.
    pub fn open(dir: &Path, local_data_dir: &Path) -> SettingsStore {
        Self::open_on(dir, local_data_dir, &date::today_local())
    }

    /// Как [`open`](Self::open), но «сегодня» (`YYYY-MM-DD`) задаётся явно.
    fn open_on(dir: &Path, local_data_dir: &Path, today: &str) -> SettingsStore {
        let path = dir.join(FILE_NAME);
        let store = match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&path, &text, local_data_dir, today),
            // Первый запуск.
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                logging::info(format!("Первый запуск: дата установки {today}"));
                let store = Self::new(path, installed_defaults(local_data_dir, today), true);
                if let Err(err) = store.save() {
                    logging::warn(format!(
                        "Настройки по умолчанию сохранить не удалось: {err}"
                    ));
                }
                store
            }
            // Файл есть, но не читается — перезаписывать его нельзя.
            Err(err) => {
                logging::error(format!(
                    "Файл настроек {} не прочитан, до исправления — значения по умолчанию: {err}",
                    path.display()
                ));
                Self::new(path, defaults(local_data_dir), false)
            }
        };

        let settings = &store.settings;
        logging::info(format!(
            "Настройки ({}): тема {}, язык {}, папка установки {}, дата установки {}",
            store.path.display(),
            settings.theme,
            language_label(settings.language),
            settings.install_dir.display(),
            settings.install_date.as_deref().unwrap_or("не записана")
        ));
        store
    }

    fn new(path: PathBuf, settings: Settings, writable: bool) -> Self {
        Self {
            path,
            settings,
            writable,
        }
    }

    /// Разбирает содержимое файла.
    fn parse(path: &Path, text: &str, local_data_dir: &Path, today: &str) -> SettingsStore {
        // Файл непригоден: убираем его копию рядом и начинаем с настроек по умолчанию.
        // Дата установки сохраняется, если её удалось прочитать, иначе записывается сегодняшняя.
        let reset = |reason: String, install_date: Option<String>| -> SettingsStore {
            let backup = sibling(path, BROKEN_SUFFIX);
            match fs::rename(path, &backup) {
                Ok(()) => logging::error(format!(
                    "{reason}; файл сохранён как {}, настройки — по умолчанию",
                    backup.display()
                )),
                Err(err) => logging::error(format!(
                    "{reason}; сохранить копию не удалось: {err}; настройки — по умолчанию"
                )),
            }
            let install_date = install_date.as_deref().unwrap_or(today);
            let settings = installed_defaults(local_data_dir, install_date);
            let store = Self::new(path.to_path_buf(), settings, true);
            if let Err(err) = store.save() {
                logging::warn(format!(
                    "Настройки по умолчанию сохранить не удалось: {err}"
                ));
            }
            store
        };

        let mut value: Value = match serde_json::from_str::<Value>(text) {
            Ok(value) if value.is_object() => value,
            Ok(_) => return reset("Файл настроек — не объект JSON".into(), None),
            Err(err) => return reset(format!("Файл настроек не разобран: {err}"), None),
        };

        // Нет поля версии — это самый первый формат.
        let file_version = value
            .get("schema_version")
            .and_then(Value::as_u64)
            .map_or(0, |version| version.min(u64::from(u32::MAX)) as u32)
            .max(1);
        let newer_than_app = file_version > SCHEMA_VERSION;

        if newer_than_app {
            // Файл создан более новой версией лаунчера: читаем, что понятно, но не перезаписываем.
            logging::warn(format!(
                "Файл настроек версии {file_version} новее, чем знает этот лаунчер ({SCHEMA_VERSION}): изменения не сохраняются"
            ));
        } else if file_version < SCHEMA_VERSION {
            if let Err(err) = migrate(&mut value, file_version, SCHEMA_VERSION, MIGRATIONS) {
                // Файл не трогаем: его прочитает и обновит та версия лаунчера, в которой есть шаг миграции.
                logging::error(format!(
                    "Настройки не обновлены с версии {file_version}: {err}; до исправления — значения по умолчанию"
                ));
                return Self::new(path.to_path_buf(), defaults(local_data_dir), false);
            }
        }

        let known_install_date = salvage_install_date(&value);
        let mut settings: Settings = match serde_json::from_value(value) {
            Ok(settings) => settings,
            Err(err) => {
                return reset(
                    format!("Файл настроек не соответствует формату: {err}"),
                    known_install_date,
                )
            }
        };

        let mut needs_save = false;
        if !settings.install_dir.is_absolute() {
            logging::warn(format!(
                "Папка установки «{}» — не полный путь, заменена на стандартную",
                settings.install_dir.display()
            ));
            settings.install_dir = default_install_dir(local_data_dir);
            needs_save = true;
        }
        let native = native_path(&settings.install_dir);
        if native != settings.install_dir {
            settings.install_dir = native;
            needs_save = true;
        }
        match settings.install_date.as_deref() {
            Some(text) if date::is_valid_ymd(text) => {}
            // Файл более новой версии не перезаписывается: дату в него запишет та версия, что его создала.
            // Непонятная дата из такого файла в памяти считается незаписанной.
            _ if newer_than_app => settings.install_date = None,
            Some(text) => {
                logging::warn(format!(
                    "Дата установки «{text}» не в формате YYYY-MM-DD, заменена на {today}"
                ));
                settings.install_date = Some(today.to_owned());
                needs_save = true;
            }
            // Файл создан версией, которая ещё не записывала дату установки.
            None => {
                logging::info(format!(
                    "Дата установки не была записана, записываем {today}"
                ));
                settings.install_date = Some(today.to_owned());
                needs_save = true;
            }
        }
        if !newer_than_app && settings.schema_version != SCHEMA_VERSION {
            // Файл мигрирован: сразу сохраняем в новом формате, чтобы не мигрировать при каждом запуске.
            settings.schema_version = SCHEMA_VERSION;
            needs_save = true;
        }

        let store = Self::new(path.to_path_buf(), settings, !newer_than_app);
        // Файл более новой версии не перезаписываем, даже если что-то подставили в памяти.
        if needs_save && store.writable {
            if let Err(err) = store.save() {
                logging::warn(format!(
                    "Настройки в новом формате сохранить не удалось: {err}"
                ));
            }
        }
        store
    }

    pub fn get(&self) -> &Settings {
        &self.settings
    }

    /// Применяет изменение и сохраняет файл. Если запись не удалась, настройки остаются прежними.
    pub fn update(&mut self, patch: SettingsPatch) -> AppResult<Settings> {
        let changes = patch.describe();
        let mut next = self.settings.clone();
        patch.apply(&mut next);
        next.validate()?;

        let previous = std::mem::replace(&mut self.settings, next.clone());
        if self.writable {
            if let Err(err) = self.save() {
                self.settings = previous;
                let message = format!("Не удалось сохранить настройки: {err}");
                logging::error(format!("{message} ({})", self.path.display()));
                return Err(AppError::msg(message));
            }
        }
        if !changes.is_empty() {
            logging::info(format!("Настройки изменены: {changes}"));
        }
        Ok(next)
    }

    fn save(&self) -> AppResult<()> {
        let mut text = serde_json::to_string_pretty(&self.settings)?;
        text.push('\n');
        write_atomic(&self.path, text.as_bytes())
    }
}

pub(crate) fn lock(store: &Mutex<SettingsStore>) -> MutexGuard<'_, SettingsStore> {
    // Отравленный мьютекс (паника в другом потоке) не должен лишать приложение настроек.
    store
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Состояние Tauri: настройки общие для всех команд.
pub struct SettingsState(pub Mutex<SettingsStore>);

#[tauri::command]
pub fn get_settings(state: State<'_, SettingsState>) -> Settings {
    lock(&state.0).get().clone()
}

#[tauri::command]
pub fn update_settings(
    state: State<'_, SettingsState>,
    patch: SettingsPatch,
) -> AppResult<Settings> {
    lock(&state.0).update(patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Условная папка пользователя: тесты не зависят от машины.
    fn local() -> &'static Path {
        Path::new(r"C:\Users\Tester\AppData\Local")
    }

    /// Своя пустая папка во временной директории; удаляется вместе с `TestDir`.
    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join("shadowcrack-tests").join(format!(
                "{}-{}",
                name,
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("создать папку теста");
            TestDir(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn settings_path(&self) -> PathBuf {
            self.0.join(FILE_NAME)
        }

        fn read_settings(&self) -> Settings {
            let text = fs::read_to_string(self.settings_path()).expect("прочитать файл настроек");
            serde_json::from_str(&text).expect("файл настроек разбирается")
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// «Сегодня» в тестах: дата установки не зависит от часов машины.
    const TODAY: &str = "2026-12-12";

    fn open(dir: &TestDir) -> SettingsStore {
        SettingsStore::open_on(dir.path(), local(), TODAY)
    }

    /// Настройки после первого запуска: значения по умолчанию и сегодняшняя дата установки.
    fn fresh() -> Settings {
        installed_defaults(local(), TODAY)
    }

    fn patch(text: &str) -> SettingsPatch {
        serde_json::from_str(text).expect("патч разбирается")
    }

    /// Как путь из тестовых данных (записан через `/`) должен выглядеть в настройках.
    fn native(text: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(text.replace('/', "\\"))
        } else {
            PathBuf::from(text)
        }
    }

    #[test]
    fn defaults_match_readme() {
        let settings = defaults(local());
        assert_eq!(settings.schema_version, SCHEMA_VERSION);
        assert_eq!(
            settings.install_dir,
            local().join("ShadowCrack").join("Games")
        );
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.language, None);
        assert_eq!(settings.speed_limit_kbps, None);
        assert!(settings.discord_presence);
        assert!(!settings.autostart);
        assert!(!settings.start_minimized);
        assert_eq!(settings.install_date, None);
    }

    #[test]
    fn field_names_match_readme() {
        // В файл поля идут в порядке структуры, версия схемы — первой.
        let text = serde_json::to_string_pretty(&fresh()).unwrap();
        let keys: Vec<&str> = text
            .lines()
            // Строки вида `"поле": значение`; скобки и пустые строки отсеиваются.
            .filter_map(|line| line.split('"').nth(1))
            .collect();
        assert_eq!(
            keys,
            [
                "schema_version",
                "install_dir",
                "theme",
                "language",
                "speed_limit_kbps",
                "discord_presence",
                "autostart",
                "start_minimized",
                "install_date",
            ]
        );
        assert!(text.contains("\"theme\": \"dark\""));
        assert!(text.contains("\"language\": null"));
    }

    #[test]
    fn missing_and_unknown_fields_are_tolerated() {
        let settings: Settings =
            serde_json::from_str(r#"{"theme":"light","future_field":true}"#).unwrap();
        assert_eq!(settings.theme, Theme::Light);
        assert!(settings.discord_presence);
        assert_eq!(settings.schema_version, 1);
    }

    #[test]
    fn invalid_field_value_is_an_error() {
        assert!(serde_json::from_str::<Settings>(r#"{"theme":"blue"}"#).is_err());
        assert!(serde_json::from_str::<Settings>(r#"{"autostart":"да"}"#).is_err());
    }

    #[test]
    fn first_run_creates_file_with_defaults() {
        let dir = TestDir::new("first-run");
        let store = open(&dir);

        assert_eq!(dir.read_settings(), fresh());
        assert_eq!(store.get(), &fresh());
    }

    #[test]
    fn existing_file_is_read() {
        let dir = TestDir::new("read");
        fs::write(
            dir.settings_path(),
            r#"{"schema_version":1,"install_dir":"D:/Games/SC","theme":"light","language":"en","speed_limit_kbps":512,"discord_presence":false}"#,
        )
        .unwrap();

        let settings = open(&dir).get().clone();
        assert_eq!(settings.schema_version, 1);
        assert_eq!(settings.install_dir, native("D:/Games/SC"));
        assert_eq!(settings.theme, Theme::Light);
        assert_eq!(settings.language, Some(Language::En));
        assert_eq!(settings.speed_limit_kbps, Some(512));
        assert!(!settings.discord_presence);
        assert!(settings.autostart == defaults(local()).autostart);
    }

    #[test]
    fn missing_install_dir_becomes_default() {
        let dir = TestDir::new("no-install-dir");
        fs::write(dir.settings_path(), r#"{"theme":"light"}"#).unwrap();

        let store = open(&dir);

        assert_eq!(store.get().install_dir, defaults(local()).install_dir);
        assert_eq!(
            dir.read_settings().install_dir,
            defaults(local()).install_dir
        );
    }

    #[test]
    fn relative_install_dir_in_file_is_replaced_by_default() {
        let dir = TestDir::new("relative-in-file");
        fs::write(
            dir.settings_path(),
            r#"{"install_dir":"games/relative","theme":"light"}"#,
        )
        .unwrap();

        let settings = open(&dir);
        assert_eq!(settings.get().install_dir, defaults(local()).install_dir);
        assert_eq!(settings.get().theme, Theme::Light);
        assert_eq!(
            dir.read_settings().install_dir,
            defaults(local()).install_dir
        );
    }

    #[test]
    fn broken_file_is_kept_beside_and_defaults_are_used() {
        for (name, content) in [
            ("broken-json", "{ это не JSON"),
            ("broken-shape", "[1, 2, 3]"),
            ("broken-value", r#"{"theme":5}"#),
        ] {
            let dir = TestDir::new(name);
            fs::write(dir.settings_path(), content).unwrap();

            let store = open(&dir);

            assert_eq!(store.get(), &fresh(), "{name}");
            let backup = fs::read_to_string(sibling(&dir.settings_path(), BROKEN_SUFFIX))
                .expect("копия испорченного файла");
            assert_eq!(backup, content, "{name}");
            assert_eq!(dir.read_settings(), fresh(), "{name}");
        }
    }

    #[test]
    fn update_changes_memory_and_file() {
        let dir = TestDir::new("update");
        let mut store = open(&dir);

        let updated = store
            .update(patch(
                r#"{"theme":"light","install_dir":"E:/SC Games","language":"en","speed_limit_kbps":1024}"#,
            ))
            .unwrap();

        assert_eq!(updated.theme, Theme::Light);
        assert_eq!(updated.install_dir, native("E:/SC Games"));
        assert_eq!(updated.language, Some(Language::En));
        assert_eq!(updated.speed_limit_kbps, Some(1024));
        assert_eq!(store.get(), &updated);
        assert_eq!(dir.read_settings(), updated);
    }

    #[test]
    fn update_touches_only_listed_fields() {
        let dir = TestDir::new("partial");
        let mut store = open(&dir);
        store.update(patch(r#"{"theme":"light"}"#)).unwrap();

        let updated = store
            .update(patch(r#"{"discord_presence":false}"#))
            .unwrap();

        assert_eq!(updated.theme, Theme::Light);
        assert!(!updated.discord_presence);
        assert_eq!(updated.install_dir, defaults(local()).install_dir);
    }

    #[test]
    fn empty_patch_changes_nothing() {
        let dir = TestDir::new("empty-patch");
        let mut store = open(&dir);

        let updated = store.update(SettingsPatch::default()).unwrap();

        assert_eq!(updated, fresh());
        assert_eq!(dir.read_settings(), fresh());
    }

    #[test]
    fn install_dir_uses_native_separators() {
        let dir = TestDir::new("native-separators");
        let mut store = open(&dir);

        // При изменении…
        let updated = store
            .update(patch(r#"{"install_dir":"E:/SC Games"}"#))
            .unwrap();
        assert_eq!(updated.install_dir, native("E:/SC Games"));
        assert_eq!(dir.read_settings().install_dir, native("E:/SC Games"));

        // …и при чтении из файла.
        fs::write(dir.settings_path(), r#"{"install_dir":"F:/Games/SC"}"#).unwrap();
        let store = open(&dir);
        assert_eq!(store.get().install_dir, native("F:/Games/SC"));
        assert_eq!(dir.read_settings().install_dir, native("F:/Games/SC"));
    }

    #[test]
    fn null_clears_optional_fields() {
        let dir = TestDir::new("clear");
        let mut store = open(&dir);
        store
            .update(patch(r#"{"language":"en","speed_limit_kbps":512}"#))
            .unwrap();

        let updated = store
            .update(patch(r#"{"language":null,"speed_limit_kbps":null}"#))
            .unwrap();

        assert_eq!(updated.language, None);
        assert_eq!(updated.speed_limit_kbps, None);
    }

    #[test]
    fn missing_optional_field_in_patch_keeps_value() {
        let dir = TestDir::new("keep-optional");
        let mut store = open(&dir);
        store
            .update(patch(r#"{"language":"en","speed_limit_kbps":512}"#))
            .unwrap();

        let updated = store.update(patch(r#"{"autostart":true}"#)).unwrap();

        assert_eq!(updated.language, Some(Language::En));
        assert_eq!(updated.speed_limit_kbps, Some(512));
        assert!(updated.autostart);
    }

    #[test]
    fn zero_speed_limit_means_no_limit() {
        let dir = TestDir::new("zero-limit");
        let mut store = open(&dir);
        store.update(patch(r#"{"speed_limit_kbps":512}"#)).unwrap();

        let updated = store.update(patch(r#"{"speed_limit_kbps":0}"#)).unwrap();

        assert_eq!(updated.speed_limit_kbps, None);
    }

    #[test]
    fn relative_install_dir_is_rejected_and_nothing_changes() {
        let dir = TestDir::new("reject-relative");
        let mut store = open(&dir);

        let err = store
            .update(patch(r#"{"install_dir":"games/relative","theme":"light"}"#))
            .unwrap_err();

        assert!(err.to_string().contains("Папка установки"), "{err}");
        assert_eq!(store.get(), &fresh());
        assert_eq!(dir.read_settings(), fresh());
    }

    #[test]
    fn failed_save_keeps_previous_settings() {
        let dir = TestDir::new("save-fails");
        let mut store = open(&dir);
        // На месте settings.json — папка: переименовать поверх неё нельзя.
        fs::remove_file(dir.settings_path()).unwrap();
        fs::create_dir(dir.settings_path()).unwrap();

        let result = store.update(patch(r#"{"theme":"light"}"#));

        assert!(result.is_err());
        assert_eq!(store.get(), &fresh());
        assert!(!sibling(&dir.settings_path(), TMP_SUFFIX).exists());
    }

    #[test]
    fn file_from_newer_version_is_read_but_not_overwritten() {
        let dir = TestDir::new("newer");
        let original = r#"{"schema_version":99,"theme":"light","future_field":1}"#;
        fs::write(dir.settings_path(), original).unwrap();
        let mut store = open(&dir);
        assert_eq!(store.get().theme, Theme::Light);
        assert_eq!(store.get().schema_version, 99);

        store
            .update(patch(r#"{"discord_presence":false}"#))
            .unwrap();

        assert!(
            !store.get().discord_presence,
            "в памяти изменение применилось"
        );
        assert_eq!(fs::read_to_string(dir.settings_path()).unwrap(), original);
    }

    #[test]
    fn missing_version_is_the_first_schema() {
        let dir = TestDir::new("no-version");
        fs::write(dir.settings_path(), r#"{"theme":"light"}"#).unwrap();

        let settings = open(&dir);

        assert_eq!(settings.get().schema_version, SCHEMA_VERSION);
        assert!(settings.get().theme == Theme::Light);
    }

    #[test]
    fn migrations_cover_every_version() {
        assert_eq!(MIGRATIONS.len(), (SCHEMA_VERSION - 1) as usize);
    }

    #[test]
    fn migrate_runs_every_step_in_order() {
        fn add_trace(value: &mut Value) -> AppResult<()> {
            value["trace"] = json!(["первый"]);
            Ok(())
        }
        fn append_trace(value: &mut Value) -> AppResult<()> {
            value["trace"]
                .as_array_mut()
                .ok_or_else(|| AppError::msg("нет массива trace"))?
                .push(json!("второй"));
            Ok(())
        }
        fn fail(_: &mut Value) -> AppResult<()> {
            Err(AppError::msg("файл повреждён"))
        }

        let mut value = json!({});
        migrate(&mut value, 1, 3, &[add_trace, append_trace]).unwrap();
        assert_eq!(value, json!({ "trace": ["первый", "второй"] }));

        // Уже актуальная версия — шаги не выполняются.
        migrate(&mut value, 3, 3, &[fail]).unwrap();
        assert_eq!(value, json!({ "trace": ["первый", "второй"] }));

        // Ошибка шага останавливает миграцию, в сообщении — какой шаг.
        let err = migrate(&mut value, 1, 3, &[add_trace, fail]).unwrap_err();
        assert_eq!(err.to_string(), "миграция 2 → 3: файл повреждён");

        // Шаг для каждой версии должен быть описан.
        let err = migrate(&mut value, 1, 3, &[add_trace]).unwrap_err();
        assert_eq!(err.to_string(), "нет шага миграции 2 → 3");
    }

    #[test]
    fn describe_lists_changed_fields() {
        assert_eq!(SettingsPatch::default().describe(), "");
        assert_eq!(
            patch(r#"{"theme":"light","speed_limit_kbps":null}"#).describe(),
            "тема = light, лимит скорости = нет"
        );
    }

    #[test]
    fn first_run_writes_install_date() {
        let dir = TestDir::new("install-date-first-run");
        let store = open(&dir);

        assert_eq!(store.get().install_date.as_deref(), Some(TODAY));
        assert_eq!(dir.read_settings().install_date.as_deref(), Some(TODAY));
    }

    #[test]
    fn install_date_is_written_only_once() {
        let dir = TestDir::new("install-date-once");
        open(&dir);

        // Следующие запуски в другие дни дату не меняют и файл не перезаписывают.
        let before = fs::read_to_string(dir.settings_path()).unwrap();
        let later = SettingsStore::open_on(dir.path(), local(), "2027-03-01");
        assert_eq!(later.get().install_date.as_deref(), Some(TODAY));
        assert_eq!(fs::read_to_string(dir.settings_path()).unwrap(), before);
    }

    #[test]
    fn install_date_survives_updates() {
        let dir = TestDir::new("install-date-updates");
        let mut store = open(&dir);

        let updated = store
            .update(patch(r#"{"theme":"light","language":"en"}"#))
            .unwrap();

        assert_eq!(updated.install_date.as_deref(), Some(TODAY));
        assert_eq!(dir.read_settings().install_date.as_deref(), Some(TODAY));
    }

    #[test]
    fn patch_cannot_change_install_date() {
        let dir = TestDir::new("install-date-patch");
        let mut store = open(&dir);

        let updated = store
            .update(patch(r#"{"install_date":"2000-01-01"}"#))
            .unwrap();

        assert_eq!(updated.install_date.as_deref(), Some(TODAY));
        assert_eq!(dir.read_settings().install_date.as_deref(), Some(TODAY));
    }

    #[test]
    fn existing_install_date_is_kept() {
        let dir = TestDir::new("install-date-kept");
        let original = r#"{"schema_version":1,"install_dir":"/games","install_date":"2026-12-01"}"#;
        fs::write(dir.settings_path(), original).unwrap();

        let store = open(&dir);

        assert_eq!(store.get().install_date.as_deref(), Some("2026-12-01"));
        if !cfg!(windows) {
            // Ничего не менялось — файл не перезаписывается.
            // (На Windows путь «/games» не полный и заменяется — файл перезаписывается.)
            assert_eq!(fs::read_to_string(dir.settings_path()).unwrap(), original);
        }
        assert_eq!(
            dir.read_settings().install_date.as_deref(),
            Some("2026-12-01")
        );
    }

    #[test]
    fn missing_install_date_in_existing_file_is_written() {
        // Файл от версии, которая ещё не записывала дату: остальные настройки не теряются.
        for (name, content) in [
            ("install-date-missing", r#"{"theme":"light"}"#),
            (
                "install-date-null",
                r#"{"theme":"light","install_date":null}"#,
            ),
        ] {
            let dir = TestDir::new(name);
            fs::write(dir.settings_path(), content).unwrap();

            let store = open(&dir);

            assert_eq!(store.get().install_date.as_deref(), Some(TODAY), "{name}");
            assert_eq!(store.get().theme, Theme::Light, "{name}");
            let saved = dir.read_settings();
            assert_eq!(saved.install_date.as_deref(), Some(TODAY), "{name}");
            assert_eq!(saved.theme, Theme::Light, "{name}");
        }
    }

    #[test]
    fn malformed_install_date_is_replaced() {
        for (name, bad) in [
            ("install-date-format", "12.12.2026"),
            ("install-date-impossible", "2026-02-30"),
            ("install-date-empty", ""),
        ] {
            let dir = TestDir::new(name);
            fs::write(
                dir.settings_path(),
                format!(r#"{{"theme":"light","install_date":"{bad}"}}"#),
            )
            .unwrap();

            let store = open(&dir);

            assert_eq!(store.get().install_date.as_deref(), Some(TODAY), "{name}");
            assert_eq!(store.get().theme, Theme::Light, "{name}");
            assert_eq!(
                dir.read_settings().install_date.as_deref(),
                Some(TODAY),
                "{name}"
            );
        }
    }

    #[test]
    fn broken_file_keeps_valid_install_date() {
        let dir = TestDir::new("install-date-broken-file");
        fs::write(
            dir.settings_path(),
            r#"{"theme":5,"install_date":"2026-12-01"}"#,
        )
        .unwrap();

        let store = open(&dir);

        // Остальные настройки сброшены, а дата установки — прежняя.
        let expected = installed_defaults(local(), "2026-12-01");
        assert_eq!(store.get(), &expected);
        assert_eq!(dir.read_settings(), expected);
    }

    #[test]
    fn newer_file_gets_no_install_date() {
        let dir = TestDir::new("install-date-newer");
        for (content, expected) in [
            (r#"{"schema_version":99}"#, None),
            (r#"{"schema_version":99,"install_date":"вчера"}"#, None),
            (
                r#"{"schema_version":99,"install_date":"2026-12-01"}"#,
                Some("2026-12-01"),
            ),
        ] {
            fs::write(dir.settings_path(), content).unwrap();

            let store = open(&dir);

            assert_eq!(store.get().install_date.as_deref(), expected, "{content}");
            assert_eq!(
                fs::read_to_string(dir.settings_path()).unwrap(),
                content,
                "файл не перезаписан"
            );
        }
    }
}
