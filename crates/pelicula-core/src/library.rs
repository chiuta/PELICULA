// SPDX-License-Identifier: Apache-2.0
//! Biblioteca locală: index JSON al înregistrărilor și capturilor, cu
//! etichete, colecții, note și căutare.

use crate::config::{data_dir, write_atomic};
use crate::random_hex;
use crate::tr;
use anyhow::{anyhow, Result};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Image,
    Audio,
    Gif,
    Other,
}

impl Kind {
    pub fn from_path(p: &Path) -> Kind {
        match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
            "mp4" | "mkv" | "webm" | "mov" | "avi" => Kind::Video,
            "png" | "jpg" | "jpeg" | "webp" | "bmp" => Kind::Image,
            "m4a" | "opus" | "ogg" | "mp3" | "wav" | "flac" => Kind::Audio,
            "gif" => Kind::Gif,
            _ => Kind::Other,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub path: PathBuf,
    pub kind: Kind,
    pub created: DateTime<Local>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub duration_secs: Option<f64>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub collections: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub encrypted: bool,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Library {
    #[serde(skip)]
    path: PathBuf,
    pub items: Vec<Item>,
}

fn normalize(tag: &str) -> String {
    tag.trim().trim_start_matches('#').to_lowercase()
}

impl Library {
    pub fn default_path() -> PathBuf {
        data_dir().join("library.json")
    }

    pub fn open_default() -> Library {
        Library::open(&Self::default_path())
    }

    /// Deschide indexul; un fișier lipsă sau corupt dă o bibliotecă goală
    /// (cel corupt este păstrat cu extensia `.corupt`).
    pub fn open(path: &Path) -> Library {
        let mut lib = match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str::<Library>(&text).unwrap_or_else(|_| {
                let _ = std::fs::copy(path, path.with_extension("json.corupt"));
                Library::default()
            }),
            Err(_) => Library::default(),
        };
        lib.path = path.to_path_buf();
        lib
    }

    /// O modificare atomică: sub zăvor se reîncarcă indexul de pe disc, se aplică
    /// schimbarea și se salvează. Astfel interfața grafică și linia de comandă
    /// nu își pierd una alteia modificările, chiar dacă lucrează în același timp.
    fn txn<R>(&mut self, f: impl FnOnce(&mut Vec<Item>) -> Result<R>) -> Result<R> {
        let path = self.path.clone();
        let (items, out) = crate::config::with_lock(&path, || {
            let mut items = match std::fs::read_to_string(&path) {
                Ok(text) => match serde_json::from_str::<Library>(&text) {
                    Ok(l) => l.items,
                    Err(_) => {
                        // Indexul s-a stricat după deschidere: se păstrează o copie înainte de a scrie peste el.
                        if !text.trim().is_empty() {
                            let _ = std::fs::write(path.with_extension(format!("json.corupt-{}", Local::now().format("%Y%m%d-%H%M%S"))), &text);
                        }
                        Vec::new()
                    }
                },
                Err(_) => Vec::new(),
            };
            let out = f(&mut items)?;
            let snapshot = Library { path: PathBuf::new(), items };
            write_atomic(&path, serde_json::to_string_pretty(&snapshot)?.as_bytes())?;
            Ok((snapshot.items, out))
        })?;
        self.items = items;
        Ok(out)
    }

    /// Reîncarcă indexul de pe disc (după ce l-a schimbat alt proces).
    pub fn reload(&mut self) {
        let fresh = Library::open(&self.path);
        self.items = fresh.items;
    }

    /// Adaugă un fișier (sau întoarce intrarea existentă pentru aceeași cale).
    pub fn add(&mut self, path: &Path, duration_secs: Option<f64>) -> Result<String> {
        // Calea se păstrează absolută: una relativă ar indica alt fișier când se schimbă directorul curent
        // (și ar putea fi ștearsă din greșeală cu `remove --delete-file`).
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.txn(|items| {
            if let Some(it) = items.iter().find(|i| i.path == path) {
                return Ok(it.id.clone());
            }
            let id = random_hex(4);
            let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            items.push(Item {
                id: id.clone(),
                path: path.clone(),
                kind: Kind::from_path(&path),
                created: Local::now(),
                title,
                duration_secs,
                tags: Vec::new(),
                collections: Vec::new(),
                notes: String::new(),
                encrypted: false,
            });
            Ok(id)
        })
    }

    fn resolve<'a>(items: &'a [Item], id: &str) -> Result<&'a Item> {
        // Un prefix gol sau de o literă ar putea nimeri (și șterge) un element neintenționat.
        if id.len() < 3 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(anyhow!("{}", tr!("identificator invalid „{}” (cel puțin 3 caractere hexazecimale)", id)));
        }
        let hits: Vec<&Item> = items.iter().filter(|i| i.id.starts_with(id)).collect();
        match hits.len() {
            1 => Ok(hits[0]),
            0 => Err(anyhow!("{}", tr!("nu există niciun element cu identificatorul „{}”", id))),
            _ => Err(anyhow!("{}", tr!("identificatorul „{}” este ambiguu", id))),
        }
    }

    /// Găsește după identificator complet sau după un prefix unic.
    pub fn find(&self, id: &str) -> Result<&Item> {
        Self::resolve(&self.items, id)
    }

    /// Aplică o schimbare pe un element, atomic.
    pub fn edit(&mut self, id: &str, f: impl FnOnce(&mut Item)) -> Result<()> {
        self.txn(|items| {
            let full = Self::resolve(items, id)?.id.clone();
            let it = items.iter_mut().find(|i| i.id == full).expect("tocmai găsit");
            f(it);
            Ok(())
        })
    }

    pub fn tag(&mut self, id: &str, tag: &str, add: bool) -> Result<()> {
        let t = normalize(tag);
        self.edit(id, |it| {
            it.tags.retain(|x| *x != t);
            if add && !t.is_empty() {
                it.tags.push(t);
                it.tags.sort();
            }
        })
    }

    pub fn collect(&mut self, id: &str, collection: &str, add: bool) -> Result<()> {
        let c = collection.trim().to_string();
        self.edit(id, |it| {
            it.collections.retain(|x| *x != c);
            if add && !c.is_empty() {
                it.collections.push(c);
                it.collections.sort();
            }
        })
    }

    /// Mută intrarea care arată spre `old` pe calea `new` (după criptare/decriptare).
    pub fn relocate(&mut self, old: &Path, new: &Path, encrypted: bool) -> Result<bool> {
        let (old, new) = (old.to_path_buf(), new.to_path_buf());
        self.txn(|items| {
            let Some(it) = items.iter_mut().find(|i| i.path == old) else { return Ok(false) };
            it.path = new;
            it.encrypted = encrypted;
            Ok(true)
        })
    }

    /// Scoate din index; opțional șterge și fișierul.
    pub fn remove(&mut self, id: &str, delete_file: bool) -> Result<PathBuf> {
        self.txn(|items| {
            let full = Self::resolve(items, id)?.id.clone();
            let pos = items.iter().position(|i| i.id == full).expect("tocmai găsit");
            // Întâi fișierul: dacă ștergerea eșuează, indexul rămâne neschimbat.
            if delete_file && items[pos].path.exists() {
                if items[pos].path.is_relative() {
                    anyhow::bail!(
                        "{}",
                        tr!("calea fișierului este relativă („{}”); nu îl șterg, ca să nu lovesc alt fișier. Ștergeți-l manual", items[pos].path.display())
                    );
                }
                std::fs::remove_file(&items[pos].path)?;
            }
            Ok(items.remove(pos).path)
        })
    }

    /// Căutare: toate cuvintele trebuie să apară în titlu, note, etichete,
    /// colecții sau numele fișierului; `#eticheta` cere eticheta exactă.
    pub fn search(&self, query: &str) -> Vec<&Item> {
        let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
        let mut v: Vec<&Item> = self
            .items
            .iter()
            .filter(|it| {
                words.iter().all(|w| {
                    if let Some(tag) = w.strip_prefix('#') {
                        return it.tags.iter().any(|t| t == tag);
                    }
                    it.title.to_lowercase().contains(w)
                        || it.notes.to_lowercase().contains(w)
                        || it.tags.iter().any(|t| t.contains(w.as_str()))
                        || it.collections.iter().any(|c| c.to_lowercase().contains(w.as_str()))
                        || it.path.file_name().map(|f| f.to_string_lossy().to_lowercase().contains(w.as_str())).unwrap_or(false)
                })
            })
            .collect();
        v.sort_by_key(|it| std::cmp::Reverse(it.created));
        v
    }

    pub fn all_tags(&self) -> Vec<String> {
        let mut v: Vec<String> = self.items.iter().flat_map(|i| i.tags.iter().cloned()).collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn all_collections(&self) -> Vec<String> {
        let mut v: Vec<String> = self.items.iter().flat_map(|i| i.collections.iter().cloned()).collect();
        v.sort();
        v.dedup();
        v
    }

    /// Elimină din index intrările ale căror fișiere au dispărut.
    pub fn prune_missing(&mut self) -> Result<usize> {
        self.txn(|items| {
            let before = items.len();
            items.retain(|i| i.path.exists());
            Ok(before - items.len())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_tag_search_remove() {
        let dir = tempfile::tempdir().unwrap();
        let idx = dir.path().join("library.json");
        let f1 = dir.path().join("ecran_demo.mp4");
        let f2 = dir.path().join("captura.png");
        std::fs::write(&f1, b"x").unwrap();
        std::fs::write(&f2, b"y").unwrap();

        let mut lib = Library::open(&idx);
        let a = lib.add(&f1, Some(12.5)).unwrap();
        let b = lib.add(&f2, None).unwrap();
        assert_eq!(lib.add(&f1, None).unwrap(), a, "fără dubluri");
        lib.tag(&a, "#Tutorial", true).unwrap();
        lib.tag(&a, "tutorial", true).unwrap();
        lib.collect(&b, "CNRED", true).unwrap();

        let lib2 = Library::open(&idx);
        assert_eq!(lib2.items.len(), 2);
        assert_eq!(lib2.find(&a).unwrap().tags, vec!["tutorial"]);
        assert_eq!(lib2.find(&a).unwrap().kind, Kind::Video);
        assert_eq!(lib2.search("#tutorial").len(), 1);
        assert_eq!(lib2.search("cnred captura").len(), 1);
        assert_eq!(lib2.search("inexistent").len(), 0);
        assert_eq!(lib2.all_collections(), vec!["CNRED"]);

        let mut lib = lib2;
        lib.remove(&b, true).unwrap();
        assert!(!f2.exists());
        std::fs::remove_file(&f1).unwrap();
        assert_eq!(lib.prune_missing().unwrap(), 1);
        assert!(lib.find("zz").is_err());
        assert!(lib.find("").is_err() && lib.find("a").is_err(), "prefixele prea scurte sunt respinse");
    }

    #[test]
    fn two_handles_do_not_lose_each_others_changes() {
        let dir = tempfile::tempdir().unwrap();
        let idx = dir.path().join("library.json");
        let f = dir.path().join("a.mp4");
        std::fs::write(&f, b"x").unwrap();
        let mut gui = Library::open(&idx);
        let id = gui.add(&f, None).unwrap();
        // „Linia de comandă” deschide separat și adaugă o etichetă…
        let mut cli = Library::open(&idx);
        cli.tag(&id, "din-cli", true).unwrap();
        // …iar „interfața”, cu o copie veche în memorie, schimbă titlul.
        gui.edit(&id, |it| it.title = "Titlu nou".into()).unwrap();
        let fresh = Library::open(&idx);
        let it = fresh.find(&id).unwrap();
        assert_eq!((it.title.as_str(), it.tags.clone()), ("Titlu nou", vec!["din-cli".to_string()]));
        assert_eq!(gui.find(&id).unwrap().tags, vec!["din-cli"], "copia din memorie s-a reîmprospătat");
    }

    #[test]
    fn corrupt_index_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let idx = dir.path().join("library.json");
        std::fs::write(&idx, "{ nu e json").unwrap();
        let lib = Library::open(&idx);
        assert!(lib.items.is_empty());
        assert!(dir.path().join("library.json.corupt").exists());
    }

    #[test]
    fn paths_are_stored_absolute_and_relative_ones_are_never_deleted() {
        // Regresie (audit): o cale relativă din index lovea alt fișier din directorul curent.
        let dir = tempfile::tempdir().unwrap();
        let idx = dir.path().join("library.json");
        let rel = std::path::PathBuf::from(format!("pelicula-test-rel-{}.mp4", std::process::id()));
        std::fs::write(&rel, b"x").unwrap();
        let mut lib = Library::open(&idx);
        let id = lib.add(&rel, None).unwrap();
        assert!(lib.find(&id).unwrap().path.is_absolute());
        // Intrare veche, cu cale relativă: ștergerea fișierului este refuzată, indexul rămâne neschimbat.
        let old = Item { id: "deadbeef".into(), path: rel.clone(), ..lib.find(&id).unwrap().clone() };
        lib.txn(|items| {
            items.push(old);
            Ok(())
        })
        .unwrap();
        assert!(lib.remove("deadbeef", true).is_err());
        assert!(rel.exists(), "fișierul nu trebuie șters");
        assert!(lib.find("deadbeef").is_ok());
        std::fs::remove_file(&rel).unwrap();
    }

    #[test]
    fn index_corrupted_after_open_is_backed_up_before_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let idx = dir.path().join("library.json");
        let f = dir.path().join("a.png");
        std::fs::write(&f, b"y").unwrap();
        let mut lib = Library::open(&idx);
        lib.add(&f, None).unwrap();
        std::fs::write(&idx, "{ stricat după deschidere").unwrap();
        lib.add(&dir.path().join("b.png"), None).unwrap();
        let backups: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("corupt")).collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read_to_string(backups[0].path()).unwrap(), "{ stricat după deschidere");
    }
}
