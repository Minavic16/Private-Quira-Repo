//! RFC 3339 UTC timestamp validation without pulling a date/time crate into the
//! domain. Quira stores timestamps as UTC; API contracts expose them with `Z`.

use super::error::DomainError;

/// Validates the restricted RFC 3339 UTC form used by Quira:
/// `YYYY-MM-DDTHH:MM:SS[.fraction]Z`.
pub fn validate_rfc3339_utc(value: &str) -> Result<(), DomainError> {
    if !is_rfc3339_utc(value) {
        return Err(DomainError::Invalid {
            field: "timestamp",
            reason: "expected an RFC 3339 UTC timestamp ending in Z".to_owned(),
        });
    }
    Ok(())
}

pub fn is_rfc3339_utc(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes.last() != Some(&b'Z')
    {
        return false;
    }

    let Some(year) = digits(&value[0..4]) else {
        return false;
    };
    let Some(month) = digits(&value[5..7]) else {
        return false;
    };
    let Some(day) = digits(&value[8..10]) else {
        return false;
    };
    let Some(hour) = digits(&value[11..13]) else {
        return false;
    };
    let Some(minute) = digits(&value[14..16]) else {
        return false;
    };
    let Some(second) = digits(&value[17..19]) else {
        return false;
    };

    if year < 1 || !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 60 {
        return false;
    }
    if day < 1 || day > days_in_month(year, month) {
        return false;
    }

    if bytes.len() > 20 {
        let fraction = &value[19..value.len() - 1];
        if !fraction.starts_with('.') || fraction.len() < 2 {
            return false;
        }
        if !fraction[1..].bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
    }

    true
}

fn digits(value: &str) -> Option<u32> {
    if value.len() != 4 && value.len() != 2 {
        return None;
    }
    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_rfc3339_utc() {
        assert!(is_rfc3339_utc("2026-10-30T12:34:56Z"));
        assert!(is_rfc3339_utc("2024-02-29T00:00:00.123Z"));
    }

    #[test]
    fn rejects_non_utc_or_malformed_values() {
        assert!(!is_rfc3339_utc("2026-10-30T12:34:56+01:00"));
        assert!(!is_rfc3339_utc("2026-13-01T00:00:00Z"));
        assert!(!is_rfc3339_utc("2025-02-29T00:00:00Z"));
        assert!(!is_rfc3339_utc("2026-10-30 12:34:56Z"));
    }
}
