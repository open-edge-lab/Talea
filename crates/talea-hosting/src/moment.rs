//! Date, per come le scrivono i servizi.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Secondi dal 1970 di una data come `2026-12-29T11:57:29Z`.
pub fn seconds(date: &str) -> Option<i64> {
    let date = OffsetDateTime::parse(date, &Rfc3339).ok()?;
    Some(date.unix_timestamp())
}

#[cfg(test)]
mod tests {
    use super::seconds;

    #[test]
    fn a_date_is_the_same_moment_everywhere() {
        assert_eq!(seconds("1970-01-02T00:00:00Z"), Some(86_400));
        assert_eq!(seconds("1970-01-02T01:00:00.250+01:00"), Some(86_400));
        assert_eq!(seconds("yesterday"), None);
    }
}
