use x509_parser::parse_x509_certificate;

use crate::model::CertInfo;

/// Leser utløpsdatoen fra et DER-kodet sertifikat. `None` hvis det ikke lar seg tolke.
pub fn cert_info(der: &[u8], now_unix: i64) -> Option<CertInfo> {
    let (_, cert) = parse_x509_certificate(der).ok()?;
    let not_after = cert.validity().not_after.timestamp();
    Some(CertInfo::from_expiry(not_after, now_unix))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Selvsignert testsertifikat (EC P-256) laget med openssl.
    /// `notAfter` = 2036-12-17 17:47:44 UTC = 2_113_148_864.
    const TEST_CERT_HEX: &str = "\
3082018d30820133a00302010202141946531a5209fea38bb65520c15cb95de2\
38b592300a06082a8648ce3d040302301c311a301806035504030c1168656c73\
65736a656b6b65722e74657374301e170d3236313232303137343734345a170d\
3336313231373137343734345a301c311a301806035504030c1168656c736573\
6a656b6b65722e746573743059301306072a8648ce3d020106082a8648ce3d03\
0107034200044cb48f4bbcc37644524f694f503e8badf8d2cfab6d31358e4030\
04c8c8de96a55e52af1a34dc98e5bc61052a163900ba3d650d9067a30985b904\
67edc684be5ea3533051301d0603551d0e0416041450b3dadca87facc88196ed\
f5d3ee06e3361409e2301f0603551d2304183016801450b3dadca87facc88196\
edf5d3ee06e3361409e2300f0603551d130101ff040530030101ff300a06082a\
8648ce3d0403020348003045022028b3efe6c8fc4b66151c8866e9b9b775fdb5\
9ac68339c31e391e3c083db42ad8022100f356c0fbeeac8030c37ecd5973c4e8\
b64a0f7365abb9fdbaa4ff2b9e73d586ee";

    const NOT_AFTER: i64 = 2_113_148_864;

    fn decode_hex(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn reads_expiry_from_a_real_certificate() {
        let der = decode_hex(TEST_CERT_HEX);
        let info = cert_info(&der, NOT_AFTER - 30 * 86_400 - 60).unwrap();
        assert_eq!(info.expires, "2036-12-17");
        assert_eq!(info.days_remaining, 30);
    }

    #[test]
    fn reports_negative_days_after_expiry() {
        let der = decode_hex(TEST_CERT_HEX);
        let info = cert_info(&der, NOT_AFTER + 2 * 86_400).unwrap();
        assert_eq!(info.days_remaining, -2);
    }

    #[test]
    fn garbage_is_not_a_certificate() {
        assert_eq!(cert_info(b"this is not DER", 0), None);
        assert_eq!(cert_info(&[], 0), None);
    }
}
