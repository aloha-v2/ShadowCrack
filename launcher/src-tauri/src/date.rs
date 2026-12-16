//! Даты без сторонних крейтов: календарный день из Unix-времени, «сегодня» по местному времени
//! и проверка строк `YYYY-MM-DD` (формат дат в `settings.json` и `game.json`).

use std::time::{SystemTime, UNIX_EPOCH};

/// Дни от 1970-01-01 → (год, месяц, день). Алгоритм Говарда Хиннанта (civil_from_days).
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn format_ymd(year: i64, month: i64, day: i64) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Сегодняшняя дата по UTC, `YYYY-MM-DD`.
fn today_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format_ymd(year, month, day)
}

/// Сегодняшняя дата по местному времени пользователя, `YYYY-MM-DD`.
///
/// На Windows — `GetLocalTime` (часовой пояс и летнее время учитывает система).
#[cfg(windows)]
pub fn today_local() -> String {
    /// `SYSTEMTIME` из WinAPI.
    #[repr(C)]
    #[derive(Default)]
    struct SystemTimeRaw {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(system_time: *mut SystemTimeRaw);
    }

    let mut now = SystemTimeRaw::default();
    // SAFETY: GetLocalTime только заполняет переданную структуру SYSTEMTIME и не может завершиться ошибкой.
    unsafe { GetLocalTime(&mut now) };

    let date = format_ymd(
        i64::from(now.year),
        i64::from(now.month),
        i64::from(now.day),
    );
    if is_valid_ymd(&date) {
        date
    } else {
        today_utc()
    }
}

/// Вне Windows (разработка, тесты) — дата по UTC: лаунчер поддерживает только Windows.
#[cfg(not(windows))]
pub fn today_local() -> String {
    today_utc()
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

/// Строка — настоящая дата строго в формате `YYYY-MM-DD` (год 0001–9999, день существует в месяце).
pub fn is_valid_ymd(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = &text[range];
        if part.bytes().all(|b| b.is_ascii_digit()) {
            part.parse().ok()
        } else {
            None
        }
    };
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => return false,
    };
    year >= 1 && (1..=days_in_month).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_from_days_known_values() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        assert_eq!(civil_from_days(20_796), (2026, 12, 9));
    }

    #[test]
    fn today_is_a_valid_date() {
        let today = today_local();
        assert!(is_valid_ymd(&today), "{today}");
        assert!(today.as_str() >= "2026-01-01", "{today}");
    }

    #[test]
    fn valid_dates() {
        for text in [
            "2026-12-09",
            "2024-02-29",
            "2000-02-29",
            "0001-01-01",
            "9999-12-31",
            "2026-04-30",
        ] {
            assert!(is_valid_ymd(text), "{text}");
        }
    }

    #[test]
    fn invalid_dates() {
        for text in [
            "",
            "2026-1-09",
            "2026-12-9",
            "2026/12/09",
            "2026-12-09T00:00:00Z",
            " 2026-12-09",
            "2026-13-01",
            "2026-00-10",
            "2026-12-00",
            "2026-12-32",
            "2026-04-31",
            "2025-02-29",
            "1900-02-29",
            "0000-01-01",
            "20a6-12-09",
            "+026-12-09",
            "2026-+1-09",
            "２０２６-12-09",
        ] {
            assert!(!is_valid_ymd(text), "{text}");
        }
    }
}
