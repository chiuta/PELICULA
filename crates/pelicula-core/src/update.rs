// SPDX-License-Identifier: Apache-2.0
//! Verificarea manuală a versiunii noi. Pornește DOAR la cererea utilizatorului (`pelicula check-update`
//! sau butonul din Setări), niciodată singură. Doar citire: nu descarcă și nu instalează nimic.
//! Singurul server contactat este `api.github.com`, care vede adresa IP a utilizatorului.

use crate::tr;
use anyhow::{anyhow, bail, Result};
use serde::Deserialize;
use std::cmp::Ordering;
use std::time::Duration;

/// Serverul contactat (se spune utilizatorului înainte de contact).
pub const HOST: &str = "api.github.com";
/// Pagina pe care o poate deschide utilizatorul când există o versiune nouă.
pub const RELEASES_PAGE: &str = "https://github.com/chiuta/PELICULA/releases";
const RELEASES_API: &str = "https://api.github.com/repos/chiuta/PELICULA/releases?per_page=20";
const TAGS_API: &str = "https://api.github.com/repos/chiuta/PELICULA/tags?per_page=30";

/// Rezultatul verificării.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Versiunea instalată este cel puțin la fel de nouă ca cea mai nouă publicată.
    Latest,
    /// Există o versiune mai nouă (fără `v` în față).
    Newer(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Ident {
    Num(u64),
    Text(String),
}

/// Versiune în stil SemVer: `1.2.3` sau `1.2.3-alpha.10`; `alpha.10` este mai nouă decât `alpha.9`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    core: [u64; 4],
    pre: Vec<Ident>,
}

impl Version {
    /// Acceptă `v?<cifră>…`; orice altceva (de exemplu `engine-v1.0`) nu este o versiune.
    pub fn parse(tag: &str) -> Option<Version> {
        let s = tag.trim();
        let s = s.strip_prefix(['v', 'V']).unwrap_or(s);
        if !s.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let s = s.split('+').next().unwrap_or(s);
        let (nums, pre) = s.split_once('-').map_or((s, None), |(a, b)| (a, Some(b)));
        let mut core = [0u64; 4];
        for (i, p) in nums.split('.').enumerate() {
            *core.get_mut(i)? = p.parse().ok()?;
        }
        let pre = match pre {
            None => Vec::new(),
            Some(p) => p
                .split('.')
                .map(|i| match i.parse::<u64>() {
                    Ok(n) => Some(Ident::Num(n)),
                    Err(_) if !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => Some(Ident::Text(i.into())),
                    Err(_) => None,
                })
                .collect::<Option<Vec<_>>>()?,
        };
        Some(Version { core, pre })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core.cmp(&other.core).then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => self.pre.cmp(&other.pre),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

/// Cea mai nouă dintre etichetele date, cu textul ei fără `v`.
fn newest(tags: impl Iterator<Item = String>) -> Option<(Version, String)> {
    tags.filter_map(|t| Version::parse(&t).map(|v| (v, t.trim_start_matches(['v', 'V']).to_string()))).max_by(|a, b| a.0.cmp(&b.0))
}

fn unexpected<E>(_: E) -> anyhow::Error {
    anyhow!("{}", tr!("răspuns neașteptat de la {}", HOST))
}

/// Ciornele se sar; pre-lansările se iau în seamă.
fn newest_release(json: &str) -> Result<Option<(Version, String)>> {
    let list: Vec<Release> = serde_json::from_str(json).map_err(unexpected)?;
    Ok(newest(list.into_iter().filter(|r| !r.draft).map(|r| r.tag_name)))
}

fn newest_tag(json: &str) -> Result<Option<(Version, String)>> {
    let list: Vec<Tag> = serde_json::from_str(json).map_err(unexpected)?;
    Ok(newest(list.into_iter().map(|t| t.name)))
}

/// Logica verificării, cu descărcarea dată din afară (testele nu folosesc rețeaua).
fn check_with(current: &str, get: &dyn Fn(&str) -> Result<String>) -> Result<Outcome> {
    let mine = Version::parse(current).ok_or_else(|| unexpected(()))?;
    let mut found = newest_release(&get(RELEASES_API)?)?;
    if found.is_none() {
        found = newest_tag(&get(TAGS_API)?)?;
    }
    match found {
        None => bail!("{}", tr!("nu am găsit nicio versiune publicată")),
        Some((v, name)) if v > mine => Ok(Outcome::Newer(name)),
        Some(_) => Ok(Outcome::Latest),
    }
}

fn http_get(url: &str) -> Result<String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build();
    let request = agent.get(url).set("User-Agent", "PELICULA-check-update").set("Accept", "application/vnd.github+json");
    match request.call() {
        Ok(resp) => resp.into_string().map_err(unexpected),
        Err(ureq::Error::Status(code, _)) => bail!("{}", tr!("serverul a răspuns cu {}", code)),
        Err(e) => bail!("{}", tr!("nu am putut contacta {} (fără conexiune la internet?): {}", HOST, e)),
    }
}

/// Caută o versiune mai nouă decât `current`. Se cheamă numai la cererea utilizatorului.
pub fn check(current: &str) -> Result<Outcome> {
    check_with(current, &http_get)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap_or_else(|| panic!("{s} nu este versiune"))
    }

    #[test]
    fn versions_compare_like_semver() {
        assert!(v("0.1.0-alpha.10") > v("0.1.0-alpha.9"));
        assert!(v("v0.1.0-alpha.11") > v("0.1.0-alpha.10"));
        assert!(v("0.1.0") > v("0.1.0-rc.1") && v("0.1.0-beta.1") > v("0.1.0-alpha.99"));
        assert!(v("0.1.1-alpha.1") > v("0.1.0"));
        assert!(v("0.10.0") > v("0.9.9") && v("1.0.0") > v("0.99.0"));
        assert!(v("1.0.0-alpha.1") > v("1.0.0-alpha") && v("1.0.0-alpha.beta") > v("1.0.0-alpha.1"));
        assert_eq!(v("v1.2"), v("1.2.0"));
        assert_eq!(v("1.2.3+build.7"), v("1.2.3"));
    }

    #[test]
    fn only_version_like_tags_count() {
        for bad in ["engine-v1.0.0", "nightly", "v", "", "release-2", "1.x", "1.0.0-", "1.0.0-a..b", "1.2.3.4.5"] {
            assert!(Version::parse(bad).is_none(), "{bad}");
        }
    }

    const RELEASES: &str = r#"[
        {"tag_name":"v0.1.0-alpha.12","draft":true,"prerelease":true},
        {"tag_name":"engine-v9.0.0","draft":false},
        {"tag_name":"v0.1.0-alpha.9","draft":false,"prerelease":true},
        {"tag_name":"v0.1.0-alpha.11","draft":false,"prerelease":true,"html_url":"https://example.invalid"}
    ]"#;

    #[test]
    fn releases_skip_drafts_and_keep_prereleases() {
        assert_eq!(newest_release(RELEASES).unwrap().unwrap().1, "0.1.0-alpha.11");
        assert!(newest_release("[]").unwrap().is_none());
        assert!(newest_release(r#"{"message":"API rate limit exceeded"}"#).is_err());
        assert!(newest_release("<html>").is_err());
    }

    fn fake<'a>(releases: &'a str, tags: &'a str, seen: &'a RefCell<Vec<String>>) -> impl Fn(&str) -> Result<String> + 'a {
        move |url| {
            seen.borrow_mut().push(url.to_string());
            Ok(if url == TAGS_API { tags } else { releases }.to_string())
        }
    }

    #[test]
    fn newer_and_latest_from_releases_without_asking_for_tags() {
        let seen = RefCell::new(Vec::new());
        let get = fake(RELEASES, "[]", &seen);
        assert_eq!(check_with("0.1.0-alpha.10", &get).unwrap(), Outcome::Newer("0.1.0-alpha.11".into()));
        assert_eq!(check_with("0.1.0-alpha.11", &get).unwrap(), Outcome::Latest);
        assert_eq!(check_with("0.1.0", &get).unwrap(), Outcome::Latest);
        assert_eq!(*seen.borrow(), [RELEASES_API, RELEASES_API, RELEASES_API]);
    }

    #[test]
    fn falls_back_to_tags_when_there_are_no_releases() {
        let seen = RefCell::new(Vec::new());
        let tags = r#"[{"name":"v0.1.0-alpha.9"},{"name":"engine-v9.0.0"},{"name":"v0.1.0-alpha.10"}]"#;
        let get = fake(r#"[{"tag_name":"v2.0.0","draft":true}]"#, tags, &seen);
        assert_eq!(check_with("0.1.0-alpha.9", &get).unwrap(), Outcome::Newer("0.1.0-alpha.10".into()));
        assert_eq!(*seen.borrow(), [RELEASES_API, TAGS_API]);
        assert!(check_with("0.1.0", &fake("[]", "[]", &seen)).is_err(), "nimic publicat");
    }

    #[test]
    fn network_errors_are_passed_on() {
        let get = |_: &str| -> Result<String> { bail!("offline") };
        assert_eq!(check_with("0.1.0", &get).unwrap_err().to_string(), "offline");
    }

    #[test]
    fn current_version_is_parsable() {
        assert!(Version::parse(crate::VERSION).is_some());
    }
}
