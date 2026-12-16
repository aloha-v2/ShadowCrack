//! Блок «О приложении» на странице настроек (T-1.5): создатель, дата создания, дата установки,
//! версия и кнопка «GitHub проекта».

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::date;
use crate::error::{AppError, AppResult};
use crate::logging;
use crate::settings::{self, SettingsState};

/// Создатель приложения (шапка README).
pub const CREATOR: &str = "Aloha V2";
/// Дата создания приложения (шапка README), `YYYY.MM.DD`.
pub const CREATED: &str = "2026.12.09";
/// Версия из `Cargo.toml`; тест сверяет её с README, `tauri.conf.json` и `package.json`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Страница проекта — единственный адрес, который лаунчер открывает по кнопке.
pub const PROJECT_URL: &str = "https://github.com/aloha-v2/ShadowCrack";

/// Данные блока «О приложении». Даты — `YYYY.MM.DD`, как дата создания в README.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    pub creator: &'static str,
    pub created: &'static str,
    /// `None` — дата установки не записана (например, `settings.json` от более новой версии
    /// лаунчера, в котором её нет: такой файл не перезаписывается).
    pub installed: Option<String>,
    pub version: &'static str,
    pub project_url: &'static str,
}

impl AppInfo {
    /// `install_date` — поле `install_date` из настроек, `YYYY-MM-DD`.
    pub fn new(install_date: Option<&str>) -> AppInfo {
        AppInfo {
            creator: CREATOR,
            created: CREATED,
            installed: install_date.and_then(display_date),
            version: VERSION,
            project_url: PROJECT_URL,
        }
    }
}

/// `YYYY-MM-DD` → `YYYY.MM.DD`. Неправильная дата не показывается.
fn display_date(ymd: &str) -> Option<String> {
    date::is_valid_ymd(ymd).then(|| ymd.replace('-', "."))
}

#[tauri::command]
pub fn get_app_info(state: State<'_, SettingsState>) -> AppInfo {
    let store = settings::lock(&state.0);
    AppInfo::new(store.get().install_date.as_deref())
}

/// Открывает страницу проекта в браузере по умолчанию. Адрес с фронта не приходит, поэтому
/// открыть через лаунчер другой адрес нельзя, и прав плагина `opener` у окна нет.
/// `async` — чтобы обращение к системе не занимало главный поток окна.
#[tauri::command]
pub async fn open_project_page(app: AppHandle) -> AppResult<()> {
    match app.opener().open_url(PROJECT_URL, None::<&str>) {
        Ok(()) => {
            logging::info(format!("Открыта страница проекта {PROJECT_URL}"));
            Ok(())
        }
        Err(err) => {
            logging::error(format!(
                "Не удалось открыть страницу проекта {PROJECT_URL}: {err}"
            ));
            // Контекст («не удалось открыть…») добавляет интерфейс, сюда — только причина.
            Err(AppError::msg(err.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn install_date_is_shown_like_creation_date() {
        let info = AppInfo::new(Some("2026-12-12"));
        assert_eq!(info.installed.as_deref(), Some("2026.12.12"));
        assert_eq!(info.created, "2026.12.09");
    }

    #[test]
    fn missing_or_bad_install_date_is_not_shown() {
        assert_eq!(AppInfo::new(None).installed, None);
        for bad in ["", "12.12.2026", "2026.12.12", "2026-02-30", "2026-12-12 "] {
            assert_eq!(AppInfo::new(Some(bad)).installed, None, "{bad:?}");
        }
    }

    /// Имена полей — как в `src/lib/about.ts`.
    #[test]
    fn serializes_with_field_names_of_the_frontend() {
        let value = serde_json::to_value(AppInfo::new(Some("2026-12-12"))).expect("json");
        assert_eq!(
            value,
            json!({
                "creator": "Aloha V2",
                "created": "2026.12.09",
                "installed": "2026.12.12",
                "version": VERSION,
                "project_url": "https://github.com/aloha-v2/ShadowCrack",
            })
        );
        let value = serde_json::to_value(AppInfo::new(None)).expect("json");
        assert_eq!(value["installed"], serde_json::Value::Null);
    }

    /// Значения не придуманы: они совпадают с README, а версия одна во всех файлах сборки.
    #[test]
    fn values_match_readme_and_build_files() {
        let readme = include_str!("../../README.md");
        for line in [
            format!("- Создатель: **{CREATOR}**"),
            format!("- Дата создания приложения: **{CREATED}**"),
            format!("- Версия: **{VERSION}**"),
            format!("кнопка «GitHub проекта» → {PROJECT_URL}"),
        ] {
            assert!(readme.contains(&line), "в README нет «{line}»");
        }
        for (file, text) in [
            ("tauri.conf.json", include_str!("../tauri.conf.json")),
            ("package.json", include_str!("../../package.json")),
        ] {
            let value: serde_json::Value = serde_json::from_str(text).expect(file);
            assert_eq!(value["version"], VERSION, "версия в {file}");
        }
    }
}
