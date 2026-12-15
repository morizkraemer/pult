//! Pult's own HTTPS certificate. Browsers allow controllers (Web MIDI,
//! WebHID), wake lock and app install only on HTTPS, so pultd always serves
//! HTTPS too. Without `--tls-cert` it makes a self-signed certificate in
//! `certs/` on first run, for localhost and every address of this machine,
//! and makes a new one when an address is new or the old one runs out.
//! Each screen accepts it once (or trusts `/pult.crt`, see the manual).

use rcgen::{CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, KeyPair};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CERT: &str = "certs/pult.pem";
pub const KEY: &str = "certs/pult-key.pem";
/// What the certificate covers and the year it was made, to know when a new
/// one is needed.
const NAMES: &str = "certs/pult-names.txt";

/// Certificate and key paths, made (or remade) when needed.
pub fn own_cert() -> Result<(PathBuf, PathBuf), String> {
    let names = names();
    let year = this_year();
    let stamp = format!("{year}\n{}\n", names.join("\n"));
    let (cert, key, list) = (Path::new(CERT), Path::new(KEY), Path::new(NAMES));
    if cert.is_file() && key.is_file() {
        if let Ok(old) = std::fs::read_to_string(list) {
            let mut lines = old.lines();
            let made: i32 = lines.next().and_then(|y| y.parse().ok()).unwrap_or(0);
            let covered: Vec<&str> = lines.collect();
            // Valid for two calendar years; renewed in the second.
            if year <= made && names.iter().all(|n| covered.contains(&n.as_str())) {
                return Ok((cert.into(), key.into()));
            }
        }
    }
    let (pem, key_pem) =
        make(&names, year).map_err(|e| format!("cannot make a certificate: {e}"))?;
    std::fs::create_dir_all("certs").map_err(|e| format!("certs/: {e}"))?;
    std::fs::write(cert, pem).map_err(|e| format!("{CERT}: {e}"))?;
    std::fs::write(key, key_pem).map_err(|e| format!("{KEY}: {e}"))?;
    std::fs::write(list, stamp).map_err(|e| format!("{NAMES}: {e}"))?;
    tracing::info!("made a new HTTPS certificate for {}", names.join(", "));
    Ok((cert.into(), key.into()))
}

/// localhost, this machine's name and every IPv4 address it has.
fn names() -> Vec<String> {
    let mut v = vec!["localhost".to_string(), "127.0.0.1".to_string()];
    if let Ok(h) = std::process::Command::new("hostname").output() {
        let h = String::from_utf8_lossy(&h.stdout).trim().to_string();
        if !h.is_empty()
            && h.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        {
            let local = if h.ends_with(".local") {
                h.clone()
            } else {
                format!("{h}.local")
            };
            for n in [h, local] {
                if !v.contains(&n) {
                    v.push(n);
                }
            }
        }
    }
    if let Ok(addrs) = if_addrs::get_if_addrs() {
        for a in addrs {
            if let std::net::IpAddr::V4(ip) = a.ip() {
                let s = ip.to_string();
                if !ip.is_loopback() && !v.contains(&s) {
                    v.push(s);
                }
            }
        }
    }
    v
}

fn this_year() -> i32 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    1970 + (secs / 31_556_952) as i32
}

fn make(names: &[String], year: i32) -> Result<(String, String), rcgen::Error> {
    let mut p = CertificateParams::new(names.to_vec())?;
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "Pult");
    p.distinguished_name = dn;
    p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    // Under 825 days, which Apple devices require of a trusted certificate.
    p.not_before = rcgen::date_time_ymd(year, 1, 1);
    p.not_after = rcgen::date_time_ymd(year + 2, 1, 1);
    let key = KeyPair::generate()?;
    let cert = p.self_signed(&key)?;
    Ok((cert.pem(), key.serialize_pem()))
}

#[cfg(test)]
#[test]
fn makes_a_certificate() {
    let (pem, key) = make(&["localhost".into(), "192.168.1.20".into()], 2026).unwrap();
    assert!(pem.starts_with("-----BEGIN CERTIFICATE-----"));
    assert!(key.contains("PRIVATE KEY"));
}
