//! Liste des fichiers du projet et lecture d'un fichier.

use super::{text_of, Engine, TEXT_LIMIT};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;

/// Nombre maximal de fichiers listés.
const MAX_FILES: usize = 5000;
/// Dossiers ignorés : dépendances, résultats de compilation, environnements.
const SKIPPED: [&str; 8] = [
    "node_modules",
    "target",
    "dist",
    "build",
    "__pycache__",
    "venv",
    ".venv",
    "env",
];

impl Engine {
    /// Chemins relatifs des fichiers du projet, avec `/`, triés.
    pub fn files(&self) -> Result<Vec<String>, String> {
        let root = self.root.as_path();
        if !root.is_dir() {
            return Err("Dossier de travail introuvable.".into());
        }
        let mut dirs = vec![root.to_path_buf()];
        let mut found: Vec<String> = Vec::new();
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                // Les liens symboliques ne sont jamais suivis.
                if kind.is_symlink() {
                    continue;
                }
                if kind.is_dir() {
                    if name.starts_with('.') || SKIPPED.contains(&name.as_str()) {
                        continue;
                    }
                    dirs.push(entry.path());
                } else if kind.is_file() {
                    if let Ok(rel) = entry.path().strip_prefix(root) {
                        let path = rel
                            .components()
                            .map(|c| c.as_os_str().to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join("/");
                        found.push(path);
                        if found.len() >= MAX_FILES {
                            found.sort();
                            return Ok(found);
                        }
                    }
                }
            }
        }
        found.sort();
        Ok(found)
    }

    /// Aperçu texte d'un fichier : `text` vaut `null` pour un contenu binaire.
    pub fn read(&self, path: &str) -> Result<Value, String> {
        let file = self.inside(path)?;
        let meta = fs::metadata(&file).map_err(|_| "Fichier introuvable.".to_owned())?;
        if meta.is_dir() {
            return Err("Ce chemin est un dossier, pas un fichier.".into());
        }
        let size = meta.len();
        let mut bytes = Vec::new();
        let mut handle =
            fs::File::open(&file).map_err(|e| format!("Lecture impossible ({e})."))?;
        handle
            .by_ref()
            .take(TEXT_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Lecture impossible ({e})."))?;
        let truncated = bytes.len() as u64 > TEXT_LIMIT || size > TEXT_LIMIT;
        bytes.truncate(TEXT_LIMIT as usize);
        let text = text_of(&bytes, truncated);
        let binary = text.is_none();
        Ok(json!({
            "path": path.trim().replace('\\', "/"),
            "text": text,
            "size": size,
            "truncated": truncated,
            "binary": binary,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_dir;

    #[test]
    fn lists_files_and_skips_folders() {
        let base = temp_dir("files");
        let root = base.join("projet");
        fs::create_dir_all(root.join("src/ui")).unwrap();
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::create_dir_all(root.join(".git/objects")).unwrap();
        fs::create_dir_all(root.join("target/debug")).unwrap();
        fs::write(root.join("b.txt"), "b").unwrap();
        fs::write(root.join("a.txt"), "a").unwrap();
        fs::write(root.join("src/ui/c.js"), "c").unwrap();
        fs::write(root.join("node_modules/pkg/x.js"), "x").unwrap();
        fs::write(root.join(".git/HEAD"), "ref").unwrap();
        fs::write(root.join("target/debug/t"), "t").unwrap();
        fs::write(root.join(".cache"), "cache").unwrap();

        let engine = Engine::with_root(&root, &base.join("donnees"));
        let files = engine.files().expect("liste");
        // Seuls les dossiers cachés sont ignorés ; les fichiers cachés restent listés.
        assert_eq!(files, vec![".cache", "a.txt", "b.txt", "src/ui/c.js"]);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn reads_text_binary_and_truncated() {
        let base = temp_dir("read");
        let root = base.join("projet");
        fs::create_dir_all(root.join("dossier")).unwrap();
        fs::write(root.join("texte.txt"), "Bonjour\nà tous\n").unwrap();
        fs::write(root.join("binaire.bin"), [0x50, 0x4b, 0x00, 0x01]).unwrap();
        fs::write(root.join("invalide.bin"), [0xff, 0xfe, 0x41]).unwrap();
        let big = "a".repeat((TEXT_LIMIT + 100) as usize);
        fs::write(root.join("grand.txt"), &big).unwrap();

        let engine = Engine::with_root(&root, &base.join("donnees"));
        let text = engine.read("texte.txt").unwrap();
        assert_eq!(text["text"], "Bonjour\nà tous\n");
        assert_eq!(text["binary"], false);
        assert_eq!(text["truncated"], false);

        let binary = engine.read("binaire.bin").unwrap();
        assert!(binary["text"].is_null());
        assert_eq!(binary["binary"], true);

        let invalid = engine.read("invalide.bin").unwrap();
        assert!(invalid["text"].is_null());
        assert_eq!(invalid["binary"], true);

        let cut = engine.read("grand.txt").unwrap();
        assert_eq!(cut["truncated"], true);
        assert_eq!(cut["binary"], false);
        assert_eq!(cut["text"].as_str().unwrap().len() as u64, TEXT_LIMIT);
        assert_eq!(cut["size"], TEXT_LIMIT + 100);

        assert!(engine.read("dossier").is_err());
        assert!(engine.read("absent.txt").is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn truncated_multibyte_tail_is_not_binary() {
        // Un fichier dont la coupure tombe au milieu d'un caractère accentué.
        let mut bytes = vec![b'a'; TEXT_LIMIT as usize - 1];
        bytes.extend_from_slice("é".as_bytes());
        let text = text_of(&bytes[..TEXT_LIMIT as usize], true);
        assert_eq!(text.as_deref().map(|t| t.len()), Some(TEXT_LIMIT as usize - 1));
        // Sans troncature, le même contenu coupé est bien invalide.
        assert!(text_of(&bytes[..TEXT_LIMIT as usize], false).is_none());
    }
}
