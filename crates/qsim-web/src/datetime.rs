//! Дата/время без сторонних зависимостей: RFC3339-строки (как Django `datetime.now()`)
//! и форматирование в духе Django-фильтра `date:"d.m.Y H:i"`.

use std::time::{SystemTime, UNIX_EPOCH};

/// Текущее время в формате `YYYY-MM-DDTHH:MM:SSZ` (UTC).
pub fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mm, ss) = civil_from_unix(secs as i64);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Разбор даты, хранимой в `YYYY-MM-DDTHH:MM:SS[Z]` или `YYYY-MM-DD HH:MM:SS`.
fn parse_iso(s: &str) -> Option<(i64, u32, u32, u32, u32, u32)> {
    let bytes = s.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    let sep = bytes[10];
    if sep != b'T' && sep != b' ' {
        return None;
    }
    if bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    let hour: u32 = s.get(11..13)?.parse().ok()?;
    let min: u32 = s.get(14..16)?.parse().ok()?;
    let sec: u32 = s.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || day == 0 || day > 31 || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    Some((year, month, day, hour, min, sec))
}

/// Howard Hinnant's `civil_from_days` (привязка к UTC).
fn civil_from_unix(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (y, m, d, (rem / 3600) as u32, ((rem % 3600) / 60) as u32, (rem % 60) as u32)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}


/// Django-форматы вида `d.m.Y H:i` не используют `%` — транслируем их во
/// внутренний strftime-стиль перед [`format_django`].
pub fn django_date_format(fmt: &str) -> String {
    if fmt.contains('%') {
        return fmt.to_string();
    }
    const MAP: [(char, &str); 19] = [
        ('Y', "%Y"), ('y', "%y"), ('m', "%m"), ('n', "%n"), ('d', "%d"), ('j', "%j"),
        ('H', "%H"), ('i', "%i"), ('s', "%s"), ('D', "%D"), ('l', "%l"), ('M', "%M"),
        ('F', "%F"), ('A', "%A"), ('a', "%a"), ('G', "%G"), ('U', "%U"),
        (':', ":"), ('.', "."),
    ];
    fmt.chars()
        .map(|c| {
            MAP.iter()
                .find(|(k, _)| *k == c)
                .map(|(_, v)| v.to_string())
                .unwrap_or_else(|| c.to_string())
        })
        .collect()
}

/// Форматирование в духе Django `date`-фильтра: Y y m n d j H i s D l M F A a G U.
pub fn format_django(iso: &str, fmt: &str) -> Option<String> {
    let (y, mo, d, hh, mm, ss) = parse_iso(iso)?;
    let days = days_from_civil(y, mo, d);
    // 1970-01-01 = четверг; 0 = воскресенье
    let weekday = (days.rem_euclid(7) + 4).rem_euclid(7) as usize;

    const MONTHS_RU: [&str; 12] = [
        "января", "февраля", "марта", "апреля", "мая", "июня",
        "июля", "августа", "сентября", "октября", "ноября", "декабря",
    ];
    const WEEKDAYS_RU: [&str; 7] = [
        "воскресенье", "понедельник", "вторник", "среда",
        "четверг", "пятница", "суббота",
    ];

    let mut out = String::with_capacity(fmt.len() + 8);
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('Y') => out.push_str(&format!("{y:04}")),
            Some('y') => out.push_str(&format!("{:02}", y.rem_euclid(100))),
            Some('m') => out.push_str(&format!("{mo:02}")),
            Some('n') => out.push_str(&mo.to_string()),
            Some('d') => out.push_str(&format!("{d:02}")),
            Some('j') => out.push_str(&d.to_string()),
            Some('H') => out.push_str(&format!("{hh:02}")),
            Some('i') => out.push_str(&format!("{mm:02}")),
            Some('s') => out.push_str(&format!("{ss:02}")),
            Some('D') => out.push_str(&["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][weekday]),
            Some('l') => out.push_str(WEEKDAYS_RU[weekday]),
            Some('M') => out.push_str(
                ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
                    [(mo - 1) as usize],
            ),
            Some('F') => out.push_str(MONTHS_RU[(mo - 1) as usize]),
            Some('A') => out.push_str(if hh < 12 { "AM" } else { "PM" }),
            Some('a') => out.push_str(if hh < 12 { "am" } else { "pm" }),
            Some('G') => out.push_str(&hh.to_string()),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_django_style() {
        let translated = django_date_format("d.m.Y H:i");
        assert_eq!(
            format_django("2024-03-05T14:07:00Z", &translated).as_deref(),
            Some("05.03.2024 14:07")
        );
    }

    #[test]
    fn weekday_of_known_date() {
        // 2024-03-05 = вторник
        let translated = django_date_format("l");
        assert_eq!(
            format_django("2024-03-05T00:00:00Z", &translated).as_deref(),
            Some("вторник")
        );
    }

    #[test]
    fn rejects_garbage() {
        assert!(format_django("Ещё не входил", "%d.%m.%Y").is_none());
    }
}
