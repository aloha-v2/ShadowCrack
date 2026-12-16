//! Общий тип ошибок ядра. Команды Tauri возвращают `AppResult<T>`: ошибка уходит на фронт
//! как обычная строка с понятным пользователю сообщением, подробности пишутся в лог.

use std::fmt;

use serde::{Serialize, Serializer};

#[derive(Debug)]
pub enum AppError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Db(rusqlite::Error),
    /// Любая другая ошибка с готовым сообщением.
    Message(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn msg(text: impl Into<String>) -> Self {
        AppError::Message(text.into())
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Io(err) => write!(f, "Ошибка файловой системы: {err}"),
            AppError::Json(err) => write!(f, "Ошибка разбора данных: {err}"),
            AppError::Db(err) => write!(f, "Ошибка базы данных: {err}"),
            AppError::Message(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::Io(err) => Some(err),
            AppError::Json(err) => Some(err),
            AppError::Db(err) => Some(err),
            AppError::Message(_) => None,
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::Io(err)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::Json(err)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        AppError::Db(err)
    }
}

impl From<String> for AppError {
    fn from(text: String) -> Self {
        AppError::Message(text)
    }
}

impl From<&str> for AppError {
    fn from(text: &str) -> Self {
        AppError::Message(text.to_owned())
    }
}

/// На фронт ошибка уходит строкой (то, что показывается пользователю).
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_plain_string() {
        let json = serde_json::to_string(&AppError::msg("нет места на диске")).unwrap();
        assert_eq!(json, "\"нет места на диске\"");
    }

    #[test]
    fn io_error_converts_with_question_mark() {
        fn open_missing() -> AppResult<()> {
            std::fs::File::open("/definitely/not/here/file.bin")?;
            Ok(())
        }
        assert!(matches!(open_missing(), Err(AppError::Io(_))));
    }

    #[test]
    fn sqlite_error_converts_with_question_mark() {
        fn query_missing_table() -> AppResult<()> {
            let conn = rusqlite::Connection::open_in_memory()?;
            conn.execute("DELETE FROM nowhere", [])?;
            Ok(())
        }
        let err = query_missing_table().unwrap_err();
        assert!(matches!(err, AppError::Db(_)));
        assert!(err.to_string().starts_with("Ошибка базы данных: "));
    }
}
