/// Omregner dager siden 1970-01-01 til (år, måned, dag) i den gregorianske kalenderen.
/// Algoritmen er Howard Hinnants `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = (if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    }) as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Formaterer Unix-tid (sekunder) som `ÅÅÅÅ-MM-DD` i UTC.
pub fn format_date(unix_seconds: i64) -> String {
    let (year, month, day) = civil_from_days(unix_seconds.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_is_1970_01_01() {
        assert_eq!(format_date(0), "1970-01-01");
    }

    #[test]
    fn formats_a_known_date() {
        assert_eq!(format_date(1_700_000_000), "2023-11-14");
    }

    #[test]
    fn handles_leap_day() {
        assert_eq!(format_date(1_709_164_800), "2024-02-29");
    }

    #[test]
    fn year_2100_is_not_a_leap_year() {
        assert_eq!(format_date(4_107_542_400), "2100-03-01");
    }

    #[test]
    fn handles_the_second_before_the_epoch() {
        assert_eq!(format_date(-1), "1969-12-31");
    }

    #[test]
    fn day_changes_at_midnight_utc() {
        assert_eq!(format_date(86_399), "1970-01-01");
        assert_eq!(format_date(86_400), "1970-01-02");
    }
}
