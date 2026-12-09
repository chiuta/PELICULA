// SPDX-License-Identifier: Apache-2.0
//! Cititor DER minimal pentru certificate X.509 (RFC 5280, ITU-T X.690): extrage doar
//! data expirării și numele din subjectAltName, cât trebuie pentru a decide regenerarea.

use anyhow::{anyhow, bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const TAG_SEQUENCE: u8 = 0x30;
const TAG_OID: u8 = 0x06;
const TAG_OCTET_STRING: u8 = 0x04;
const TAG_UTC_TIME: u8 = 0x17;
const TAG_GENERALIZED_TIME: u8 = 0x18;
const TAG_VERSION: u8 = 0xA0;
const TAG_EXTENSIONS: u8 = 0xA3;
const TAG_SAN_DNS: u8 = 0x82;
const TAG_SAN_IP: u8 = 0x87;
/// OID 2.5.29.17 (subjectAltName).
const OID_SUBJECT_ALT_NAME: [u8; 3] = [0x55, 0x1D, 0x11];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CertInfo {
    /// `notAfter`, în secunde Unix (UTC).
    pub not_after_unix: i64,
    pub dns_names: Vec<String>,
    pub ips: Vec<IpAddr>,
}

/// Citește un element TLV; întoarce (etichetă, conținut, rest).
fn read_tlv(input: &[u8]) -> Result<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first().ok_or_else(|| anyhow!("{}", tr!("DER trunchiat: lipsește eticheta")))?;
    if tag & 0x1F == 0x1F {
        bail!("{}", tr!("DER: etichetele pe mai mulți octeți nu sunt acceptate"));
    }
    let (&first, rest) = rest.split_first().ok_or_else(|| anyhow!("{}", tr!("DER trunchiat: lipsește lungimea")))?;
    let (len, rest) = if first < 0x80 {
        (first as usize, rest)
    } else {
        let n = (first & 0x7F) as usize;
        if n == 0 || n > 4 || rest.len() < n {
            bail!("{}", tr!("DER: lungime invalidă"));
        }
        (rest[..n].iter().fold(0usize, |acc, b| (acc << 8) | *b as usize), &rest[n..])
    };
    if rest.len() < len {
        bail!("{}", tr!("DER trunchiat: conținut mai scurt decât lungimea declarată"));
    }
    Ok((tag, &rest[..len], &rest[len..]))
}

fn expect<'a>(input: &'a [u8], tag: u8, what: &str) -> Result<(&'a [u8], &'a [u8])> {
    let (found, body, rest) = read_tlv(input).with_context(|| tr!("la citirea câmpului {}", what).to_string())?;
    if found != tag {
        bail!("DER: pentru {what} se aștepta eticheta {tag:#04x}, s-a găsit {found:#04x}");
    }
    Ok((body, rest))
}

/// Numărul de zile de la 1970-01-01 pentru o dată din calendarul gregorian proleptic.
pub(crate) fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inversa lui [`days_from_civil`]: (an, lună, zi).
pub(crate) fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year as i32, month as u8, day as u8)
}

/// Interpretează UTCTime (`YYMMDDHHMMSSZ`) sau GeneralizedTime (`YYYYMMDDHHMMSSZ`).
pub(crate) fn parse_time(tag: u8, body: &[u8]) -> Result<i64> {
    let text = std::str::from_utf8(body).context(tr!("DER: dată care nu este text ASCII"))?;
    let digits = text.strip_suffix('Z').ok_or_else(|| anyhow!("{}", tr!("DER: data nu este în UTC (lipsește „Z”)")))?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        bail!("{}", tr!("DER: dată cu caractere nepermise"));
    }
    let num = |range: std::ops::Range<usize>| -> i64 { digits[range].parse::<i64>().unwrap_or(0) };
    let (year, rest) = match (tag, digits.len()) {
        (TAG_UTC_TIME, 12) => {
            let yy = num(0..2);
            (if yy >= 50 { 1900 + yy } else { 2000 + yy }, 2)
        }
        (TAG_GENERALIZED_TIME, 14) => (num(0..4), 4),
        _ => bail!("{}", tr!("DER: format de dată necunoscut")),
    };
    let (month, day) = (num(rest..rest + 2), num(rest + 2..rest + 4));
    let (hour, minute, second) = (num(rest + 4..rest + 6), num(rest + 6..rest + 8), num(rest + 8..rest + 10));
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        bail!("{}", tr!("DER: dată în afara intervalelor permise"));
    }
    Ok(days_from_civil(year, month as u32, day as u32) * 86_400 + hour * 3600 + minute * 60 + second)
}

fn parse_san(mut names: &[u8], info: &mut CertInfo) -> Result<()> {
    while !names.is_empty() {
        let (tag, body, rest) = read_tlv(names)?;
        names = rest;
        match (tag, body.len()) {
            (TAG_SAN_DNS, _) => info.dns_names.push(String::from_utf8_lossy(body).to_ascii_lowercase()),
            (TAG_SAN_IP, 4) => info.ips.push(IpAddr::V4(Ipv4Addr::new(body[0], body[1], body[2], body[3]))),
            (TAG_SAN_IP, 16) => {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(body);
                info.ips.push(IpAddr::V6(Ipv6Addr::from(octets)));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Extrage data expirării și subjectAltName dintr-un certificat X.509 codificat DER.
pub(crate) fn cert_info(der: &[u8]) -> Result<CertInfo> {
    let (cert, _) = expect(der, TAG_SEQUENCE, "Certificate")?;
    let (tbs, _) = expect(cert, TAG_SEQUENCE, "TBSCertificate")?;
    let (tag, _, after_first) = read_tlv(tbs)?;
    // Versiunea ([0] EXPLICIT) este opțională; dacă lipsește, primul câmp era deja numărul de serie.
    let rest = if tag == TAG_VERSION { read_tlv(after_first).context(tr!("la citirea numărului de serie"))?.2 } else { after_first };
    let (_, rest) = expect(rest, TAG_SEQUENCE, "signature")?;
    let (_, rest) = expect(rest, TAG_SEQUENCE, "issuer")?;
    let (validity, rest) = expect(rest, TAG_SEQUENCE, "validity")?;
    let (_, _, validity_rest) = read_tlv(validity).context(tr!("la citirea notBefore"))?;
    let (time_tag, time_body, _) = read_tlv(validity_rest).context(tr!("la citirea notAfter"))?;
    let mut info = CertInfo { not_after_unix: parse_time(time_tag, time_body)?, dns_names: Vec::new(), ips: Vec::new() };
    let (_, rest) = expect(rest, TAG_SEQUENCE, "subject")?;
    let (_, mut rest) = expect(rest, TAG_SEQUENCE, "subjectPublicKeyInfo")?;
    while !rest.is_empty() {
        let (tag, body, next) = read_tlv(rest)?;
        rest = next;
        if tag != TAG_EXTENSIONS {
            continue;
        }
        let (mut extensions, _) = expect(body, TAG_SEQUENCE, "Extensions")?;
        while !extensions.is_empty() {
            let (extension, next) = expect(extensions, TAG_SEQUENCE, "Extension")?;
            extensions = next;
            let (oid, mut value) = expect(extension, TAG_OID, "extnID")?;
            if oid != OID_SUBJECT_ALT_NAME {
                continue;
            }
            // Între OID și valoare poate sta câmpul opțional `critical` (BOOLEAN).
            loop {
                let (tag, body, next) = read_tlv(value)?;
                if tag == TAG_OCTET_STRING {
                    let (names, _) = expect(body, TAG_SEQUENCE, "GeneralNames")?;
                    parse_san(names, &mut info)?;
                    break;
                }
                value = next;
            }
        }
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zile_calendaristice() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2026, 12, 9), 20_796);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        for days in (-800_000..800_000).step_by(37) {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y as i64, m as u32, d as u32), days);
        }
    }

    #[test]
    fn date_utc_si_generalizate() {
        assert_eq!(parse_time(TAG_UTC_TIME, b"700101000000Z").unwrap(), 0);
        assert_eq!(parse_time(TAG_UTC_TIME, b"491231235959Z").unwrap(), days_from_civil(2049, 12, 31) * 86_400 + 86_399);
        assert_eq!(parse_time(TAG_UTC_TIME, b"500101000000Z").unwrap(), days_from_civil(1950, 1, 1) * 86_400);
        assert_eq!(parse_time(TAG_GENERALIZED_TIME, b"20500101010203Z").unwrap(), days_from_civil(2050, 1, 1) * 86_400 + 3723);
        assert!(parse_time(TAG_UTC_TIME, b"7001010000Z").is_err());
        assert!(parse_time(TAG_UTC_TIME, b"701301000000Z").is_err());
        assert!(parse_time(TAG_UTC_TIME, b"700101000000+0200").is_err());
        assert!(parse_time(TAG_GENERALIZED_TIME, b"2050010101020xZ").is_err());
    }

    #[test]
    fn tlv_lungimi() {
        assert_eq!(read_tlv(&[0x04, 0x02, 1, 2, 9]).unwrap(), (0x04, &[1u8, 2][..], &[9u8][..]));
        let mut long = vec![0x04, 0x81, 0x80];
        long.extend(std::iter::repeat_n(7u8, 128));
        assert_eq!(read_tlv(&long).unwrap().1.len(), 128);
        assert!(read_tlv(&[]).is_err());
        assert!(read_tlv(&[0x04]).is_err());
        assert!(read_tlv(&[0x04, 0x05, 1]).is_err());
        assert!(read_tlv(&[0x04, 0x80]).is_err());
        assert!(read_tlv(&[0x1F, 0x01, 0x00]).is_err());
    }

    #[test]
    fn certificat_generat_cu_rcgen() {
        let mut params = rcgen::CertificateParams::new(vec!["Exemplu.Test".to_string(), "192.0.2.9".to_string(), "2001:db8::1".to_string()]).unwrap();
        params.not_before = rcgen::date_time_ymd(2026, 1, 2);
        params.not_after = rcgen::date_time_ymd(2027, 3, 4);
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = params.self_signed(&key).unwrap();
        let info = cert_info(cert.der()).unwrap();
        assert_eq!(info.not_after_unix, days_from_civil(2027, 3, 4) * 86_400);
        assert_eq!(info.dns_names, vec!["exemplu.test".to_string()]);
        assert_eq!(info.ips, vec!["192.0.2.9".parse::<IpAddr>().unwrap(), "2001:db8::1".parse::<IpAddr>().unwrap()]);
    }

    #[test]
    fn date_stricate_nu_provoaca_panica() {
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["localhost".to_string()]).unwrap().self_signed(&key).unwrap();
        let der = cert.der().to_vec();
        assert!(cert_info(&[]).is_err());
        assert!(cert_info(b"nu este DER").is_err());
        for cut in 0..der.len() {
            assert!(cert_info(&der[..cut]).is_err(), "trunchiere la {cut}");
        }
        // Octeți modificați: rezultatul poate fi orice, dar fără panică.
        for i in 0..der.len() {
            let mut broken = der.clone();
            broken[i] ^= 0xFF;
            let _ = cert_info(&broken);
        }
    }
}
