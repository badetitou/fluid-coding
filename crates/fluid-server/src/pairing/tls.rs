//! In-memory self-signed certificate for the LAN listener (ADR-0049). Nothing is written to disk.

use std::net::Ipv4Addr;

use aws_lc_rs::digest;
use rcgen::{CertificateParams, ExtendedKeyUsagePurpose, KeyPair, date_time_ymd};

use super::registry::hex;
use crate::time::{iso_at, now_unix};

pub(crate) struct Identity {
    pub(crate) cert_pem: String,
    pub(crate) key_pem: String,
    /// SHA-256 of the DER certificate, `AB:CD:…`.
    pub(crate) fingerprint: String,
}

pub(crate) fn self_signed(ip: Ipv4Addr) -> Result<Identity, rcgen::Error> {
    let mut params = CertificateParams::new(vec![ip.to_string()])?;
    // Phones refuse certificates valid for more than ~13 months: start this month, end a year on.
    let (year, month) = year_month(&iso_at(now_unix()));
    params.not_before = date_time_ymd(year, month, 1);
    params.not_after = date_time_ymd(year + 1, month, 1);
    // Some iOS versions reject a server certificate that does not declare serverAuth.
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let key = KeyPair::generate()?;
    let cert = params.self_signed(&key)?;
    Ok(Identity {
        cert_pem: cert.pem(),
        key_pem: key.serialize_pem(),
        fingerprint: fingerprint(cert.der()),
    })
}

fn year_month(iso: &str) -> (i32, u8) {
    let year = iso.get(0..4).and_then(|y| y.parse().ok()).unwrap_or(2026);
    let month = iso.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1);
    (year, month)
}

pub(crate) fn fingerprint(der: &[u8]) -> String {
    let digest = digest::digest(&digest::SHA256, der);
    hex(digest.as_ref())
        .as_bytes()
        .chunks(2)
        .map(|pair| String::from_utf8_lossy(pair).to_uppercase())
        .collect::<Vec<_>>()
        .join(":")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_a_pem_pair_and_a_colon_fingerprint() {
        let identity = self_signed(Ipv4Addr::new(192, 168, 1, 24)).expect("cert");
        assert!(identity.cert_pem.starts_with("-----BEGIN CERTIFICATE-----"));
        assert!(identity.key_pem.contains("PRIVATE KEY"));
        assert_eq!(identity.fingerprint.split(':').count(), 32);
        assert!(
            identity
                .fingerprint
                .chars()
                .all(|c| c == ':' || c.is_ascii_hexdigit())
        );
    }

    #[test]
    fn reads_year_and_month_from_an_iso_date() {
        assert_eq!(year_month("2026-11-27T10:00:00Z"), (2026, 11));
    }
}
