mod about;
mod backdrop;
mod cache;
mod catalog;
mod date;
mod db;
mod discord;
mod downloads;
pub mod error;
mod install;
pub mod logging;
mod settings;
#[cfg(test)]
mod test_dir;
mod tray;
mod updater;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::Manager;

/// Второй запуск лаунчера не открывает вторую копию: плагин передаёт её аргументы
/// уже работающему экземпляру и завершает новый процесс, а здесь показываем окно первого.
fn single_instance() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_single_instance::init(|app, args, _cwd| {
        logging::info(format!(
            "Запущен второй экземпляр (аргументы: {args:?}) — показываем окно"
        ));
        if let Err(err) = show_main_window(app) {
            logging::warn(format!(
                "Не удалось показать окно после повторного запуска: {err}"
            ));
        }
    })
}

fn show_main_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    let window = app
        .get_webview_window("main")
        .ok_or(tauri::Error::WindowNotFound)?;
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    Ok(())
}

pub fn run() {
    // single-instance регистрируется первым: плагины настраиваются по порядку,
    // и второй экземпляр должен завершиться до остальной настройки приложения.
    let app = tauri::Builder::default()
        .plugin(single_instance())
        // Системные диалоги (выбор папки установки); разрешение — в capabilities/default.json.
        .plugin(tauri_plugin_dialog::init())
        // Открытие страницы проекта в браузере (`about::open_project_page`). Прав `opener:*` у окна
        // нет: адрес задаёт Rust, фронт не может открыть через плагин что-то другое. Поэтому
        // отключён и скрипт плагина, который перехватывает клики по внешним ссылкам <a>:
        // без прав он бы только гасил такие клики.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .setup(|app| {
            // Папка данных приложения: лог и настройки. Если её найти не удалось,
            // приложение всё равно запускается — с временной папкой.
            let data_dir = app.path().app_data_dir().unwrap_or_else(|err| {
                eprintln!("Папка данных приложения недоступна, используется временная: {err}");
                std::env::temp_dir().join("ShadowCrack")
            });
            if let Err(err) = logging::init(&data_dir.join("logs")) {
                eprintln!("Лог в файл недоступен: {err}");
            }

            // Настройки всегда доступны: нет или не читается файл — берутся значения по умолчанию.
            let local_data_dir = app.path().local_data_dir().unwrap_or_else(|err| {
                logging::warn(format!(
                    "Папка LocalAppData недоступна: {err}; папка установки по умолчанию получится относительной"
                ));
                PathBuf::new()
            });
            let store = settings::SettingsStore::open(&data_dir, &local_data_dir);
            app.manage(settings::SettingsState(Mutex::new(store)));

            // База sc.db: библиотека, история запусков, коллекции, загрузки. Приложение
            // запускается и без неё: битый файл заменяется новым, недоступный — базой в памяти.
            let db = db::Db::open(&data_dir);
            app.manage(db::DbState(Mutex::new(db)));

            // Папка кэша `cache/`: индекс каталога, changelog, `.part` загрузок. Не создалась —
            // только предупреждение в лог: кэш нужен для скорости, а не для запуска.
            let cache_dir = cache::open(&data_dir);
            app.manage(cache::CacheState(cache_dir));

            let window = app
                .get_webview_window("main")
                .ok_or("главное окно не найдено")?;
            let style = backdrop::apply(&window);
            logging::info(format!(
                "Стиль окна: эффект {:?}, радиус CSS {} px",
                style.backdrop, style.radius
            ));
            app.manage(backdrop::WindowStyleState(style));

            // Окно создано скрытым: фронт показывает его, когда готов (без «мигания» при старте).
            // Страховка на случай, если фронт не загрузился.
            let fallback = window.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(4));
                // Не трогаем уже показанное окно: оно может быть закреплено или свёрнуто.
                if fallback.is_visible().unwrap_or(false) {
                    return;
                }
                if let Err(err) = fallback.show() {
                    logging::warn(format!("Не удалось показать окно: {err}"));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            about::get_app_info,
            about::open_project_page,
            backdrop::get_window_style,
            cache::clear_cache,
            cache::get_cache_size,
            logging::log_frontend,
            settings::get_settings,
            settings::update_settings
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(err) => {
            logging::error(format!(
                "Критическая ошибка запуска приложения ShadowCrack: {err}"
            ));
            std::process::exit(1);
        }
    };
    app.run(|app, event| {
        // Tauri завершает процесс, не удаляя состояние приложения, поэтому базу закрываем сами:
        // иначе всё записанное остаётся только в журнале `sc.db-wal`, а не в самом `sc.db`.
        if let tauri::RunEvent::Exit = event {
            if let Some(db) = app.try_state::<db::DbState>() {
                db.close();
            }
        }
    });
}
