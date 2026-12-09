// SPDX-License-Identifier: Apache-2.0
//! Biblioteca locală: index JSON al înregistrărilor și capturilor, cu
//! etichete, colecții, note și căutare.

use crate::config::{data_dir, write_atomic};
use crate::random_hex;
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

    pub fn save(&self) -> Result<()> {
        write_atomic(&self.path, serde_json::to_string_pretty(self)?.as_bytes())
    }

    /// Adaugă un fișier (sau întoarce intrarea existentă pentru aceeași cale).
    pub fn add(&mut self, path: &Path, duration_secs: Option<f64>) -> Result<String> {
        if let Some(it) = self.items.iter().find(|i| i.path == path) {
            return Ok(it.id.clone());
        }
        let id = random_hex(4);
        let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.items.push(Item {
            id: id.clone(),
            path: path.to_path_buf(),
            kind: Kind::from_path(path),
            created: Local::now(),
            title,
            duration_secs,
            tags: Vec::new(),
            collections: Vec::new(),
            notes: String::new(),
            encrypted: false,
        });
        self.save()?;
        Ok(id)
    }

    /// Găsește după identificator complet sau după un prefix unic.
    pub fn find(&self, id: &str) -> Result<&Item> {
        // Un prefix gol sau de o literă ar putea nimeri (și șterge) un element neintenționat.
        if id.len() < 3 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(anyhow!("identificator invalid „{id}” (cel puțin 3 caractere hexazecimale)"));
        }
        let hits: Vec<&Item> = self.items.iter().filter(|i| i.id.starts_with(id)).collect();
        match hits.len() {
            1 => Ok(hits[0]),
            0 => Err(anyhow!("nu există niciun element cu identificatorul „{id}”")),
            _ => Err(anyhow!("identificatorul „{id}” este ambiguu")),
        }
    }

    pub fn find_mut(&mut self, id: &str) -> Result<&mut Item> {
        let full = self.find(id)?.id.clone();
        Ok(self.items.iter_mut().find(|i| i.id == full).expect("tocmai găsit"))
    }

    pub fn tag(&mut self, id: &str, tag: &str, add: bool) -> Result<()> {
        let t = normalize(tag);
        let it = self.find_mut(id)?;
        it.tags.retain(|x| *x != t);
        if add && !t.is_empty() {
            it.tags.push(t);
            it.tags.sort();
        }
        self.save()
    }

    pub fn collect(&mut self, id: &str, collection: &str, add: bool) -> Result<()> {
        let c = collection.trim().to_string();
        let it = self.find_mut(id)?;
        it.collections.retain(|x| *x != c);
        if add && !c.is_empty() {
            it.collections.push(c);
            it.collections.sort();
        }
        self.save()
    }

    /// Scoate din index; opțional șterge și fișierul.
    pub fn remove(&mut self, id: &str, delete_file: bool) -> Result<PathBuf> {
        let full = self.find(id)?.id.clone();
        let pos = self.items.iter().position(|i| i.id == full).expect("tocmai găsit");
        // Întâi fișierul: dacă ștergerea eșuează, indexul rămâne neschimbat.
        if delete_file && self.items[pos].path.exists() {
            std::fs::remove_file(&self.items[pos].path)?;
        }
        let it = self.items.remove(pos);
        self.save()?;
        Ok(it.path)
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
        let before = self.items.len();
        self.items.retain(|i| i.path.exists());
        let n = before - self.items.len();
        if n > 0 {
            self.save()?;
        }
        Ok(n)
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
    fn corrupt_index_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let idx = dir.path().join("library.json");
        std::fs::write(&idx, "{ nu e json").unwrap();
        let lib = Library::open(&idx);
        assert!(lib.items.is_empty());
        assert!(dir.path().join("library.json.corupt").exists());
    }
}
