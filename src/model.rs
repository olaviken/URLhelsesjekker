use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::dates::format_date;

/// Ett endepunkt som skal sjekkes.
#[derive(Debug, Clone, Deserialize)]
pub struct Target {
    pub url: String,
    pub expected: u16,
}

/// Hva som skjedde da vi sjekket endepunktet.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    /// Forventet statuskode, innen svartidsgrensen.
    Healthy { code: u16 },
    /// Forventet statuskode, men for tregt.
    Degraded { code: u16 },
    /// Fikk svar, men med feil statuskode.
    Unhealthy { code: u16, expected: u16 },
    /// Fikk ikke noe HTTP-svar.
    Unreachable { error: ProbeError },
}

impl Outcome {
    /// Brukes til exit-kode: `Degraded` regnes som oppe.
    pub fn is_failure(&self) -> bool {
        matches!(
            self,
            Outcome::Unhealthy { .. } | Outcome::Unreachable { .. }
        )
    }
}

/// Feil der vi ikke fikk noe HTTP-svar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum ProbeError {
    Timeout,
    /// DNS, TLS eller avvist tilkobling.
    Connect(String),
    Other(String),
}

/// Ett omdirigeringssteg som ble fulgt.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Redirect {
    pub from: String,
    pub code: u16,
    pub to: String,
    /// IP-adressen til serveren som sendte omdirigeringen, hvis kjent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
}

/// Informasjon om TLS-sertifikatet til serveren som ga det siste svaret.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CertInfo {
    /// Siste gyldige dag (UTC), på formen `ÅÅÅÅ-MM-DD`.
    pub expires: String,
    /// Hele dager igjen til sertifikatet utløper. Negativt hvis det har utløpt.
    pub days_remaining: i64,
}

impl CertInfo {
    pub fn from_expiry(expires_unix: i64, now_unix: i64) -> Self {
        CertInfo {
            expires: format_date(expires_unix),
            days_remaining: (expires_unix - now_unix).div_euclid(86_400),
        }
    }
}

/// Resultatet av én sjekk.
#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    pub url: String,
    #[serde(flatten)]
    pub outcome: Outcome,
    /// Tid til svarhodene er mottatt, summert over hele kjeden av omdirigeringer.
    /// Innholdet (body) leses ikke, så dette måler hvor raskt tjenesten begynner å svare.
    pub latency_ms: u64,
    pub checked_at_unix_ms: u64,
    /// IP-adressen til serveren som ga det siste svaret. Mangler hvis vi ikke fikk svar.
    /// Merk: bak en proxy er dette proxyens adresse.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    /// Omdirigeringer som ble fulgt, i rekkefølge. Utelates fra JSON når tom.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub redirects: Vec<Redirect>,
    /// Sertifikatinfo for https-mål. Utelates for http og når vi ikke fikk svar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cert: Option<CertInfo>,
}

/// Ren funksjon uten I/O, enkel å teste.
pub fn classify(code: u16, expected: u16, latency: Duration, slow_after: Duration) -> Outcome {
    if code != expected {
        Outcome::Unhealthy { code, expected }
    } else if latency > slow_after {
        Outcome::Degraded { code }
    } else {
        Outcome::Healthy { code }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOW: Duration = Duration::from_millis(500);

    #[test]
    fn matching_code_and_fast_is_healthy() {
        let o = classify(200, 200, Duration::from_millis(50), SLOW);
        assert_eq!(o, Outcome::Healthy { code: 200 });
    }

    #[test]
    fn matching_code_but_slow_is_degraded() {
        let o = classify(200, 200, Duration::from_millis(900), SLOW);
        assert_eq!(o, Outcome::Degraded { code: 200 });
    }

    #[test]
    fn exactly_at_limit_is_not_slow() {
        let o = classify(200, 200, SLOW, SLOW);
        assert_eq!(o, Outcome::Healthy { code: 200 });
    }

    #[test]
    fn wrong_code_is_unhealthy_even_if_fast() {
        let o = classify(503, 200, Duration::from_millis(10), SLOW);
        assert_eq!(
            o,
            Outcome::Unhealthy {
                code: 503,
                expected: 200
            }
        );
    }

    #[test]
    fn cert_info_counts_whole_days() {
        let now = 1_700_000_000;
        let cert = CertInfo::from_expiry(now + 10 * 86_400 + 5, now);
        assert_eq!(cert.expires, "2023-11-24");
        assert_eq!(cert.days_remaining, 10);
    }

    #[test]
    fn cert_info_rounds_down_partial_days() {
        let now = 1_700_000_000;
        assert_eq!(CertInfo::from_expiry(now + 86_399, now).days_remaining, 0);
    }

    #[test]
    fn expired_cert_has_negative_days() {
        let now = 1_700_000_000;
        assert_eq!(CertInfo::from_expiry(now - 1, now).days_remaining, -1);
        assert_eq!(
            CertInfo::from_expiry(now - 3 * 86_400, now).days_remaining,
            -3
        );
    }

    #[test]
    fn failure_flag_matches_exit_code_rules() {
        assert!(!Outcome::Healthy { code: 200 }.is_failure());
        assert!(!Outcome::Degraded { code: 200 }.is_failure());
        assert!(
            Outcome::Unhealthy {
                code: 500,
                expected: 200
            }
            .is_failure()
        );
        assert!(
            Outcome::Unreachable {
                error: ProbeError::Timeout
            }
            .is_failure()
        );
    }
}
