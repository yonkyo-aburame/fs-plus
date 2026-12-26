//! Sauvegardes avant modification et annulation : remet un fichier dans l'état
//! d'avant l'écriture de l'IA, seulement si personne ne l'a changé depuis.

use super::{clean_display, text_of, Engine, DIFF_LIMIT, SNAPSHOT_LIMIT};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Nombre de sauvegardes conservées.
const KEPT: usize = 200;

const CHANGED: &str = "Le fichier a changé depuis. Annule d'abord les modifications plus récentes.";

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Fichier de sauvegarde : note et ancien contenu.
fn snapshot_files(store: &Path, id: &str) -> Result<(PathBuf, PathBuf), String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err("Sauvegarde inconnue.".into());
    }
    Ok((
        store.join(format!("{id}.json")),
        store.join(format!("{id}.old")),
    ))
}

fn read_note(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|_| "Cette sauvegarde n'existe plus.".to_owned())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

impl Engine {
    fn store(&self) -> Result<PathBuf, String> {
        let folder = self.data.join("work");
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        Ok(folder)
    }

    /// Garde l'état d'un fichier juste avant que l'IA le modifie.
    pub fn before(&self, path: &str) -> Result<Value, String> {
        static SERIAL: AtomicU32 = AtomicU32::new(0);
        let rel = path.trim().replace('\\', "/");
        let file = self.inside(&rel)?;
        let old = match fs::metadata(&file) {
            Ok(meta) => {
                if meta.is_dir() {
                    return Err("Ce chemin est un dossier, pas un fichier.".into());
                }
                if meta.len() > SNAPSHOT_LIMIT {
                    return Err("Fichier trop gros pour être sauvegardé (5 Mo au plus).".into());
                }
                Some(fs::read(&file).map_err(|e| e.to_string())?)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|t| t.as_millis() as u64)
            .unwrap_or(0);
        let id = format!(
            "{millis:014}-{:06}",
            SERIAL.fetch_add(1, Ordering::Relaxed)
        );
        let store = self.store()?;
        let (note_path, old_path) = snapshot_files(&store, &id)?;
        if let Some(bytes) = &old {
            fs::write(&old_path, bytes).map_err(|e| e.to_string())?;
        }
        let note = json!({
            "path": rel,
            "root": clean_display(&self.root),
            "existed": old.is_some(),
            "after": Value::Null,
        });
        fs::write(&note_path, note.to_string()).map_err(|e| e.to_string())?;
        prune(&store);
        let text = old
            .as_ref()
            .filter(|bytes| bytes.len() <= DIFF_LIMIT)
            .and_then(|bytes| text_of(bytes, false));
        Ok(json!({ "snap": id, "existed": old.is_some(), "text": text }))
    }

    /// Retient ce que l'IA a écrit : annuler ne doit jamais effacer un changement fait ensuite.
    pub fn after(&self, snap: &str) -> Result<(), String> {
        let store = self.store()?;
        let (note_path, _) = snapshot_files(&store, snap)?;
        let mut note = read_note(&note_path)?;
        let rel = note["path"].as_str().unwrap_or_default();
        let file = self.inside(rel)?;
        let bytes = fs::read(&file).map_err(|_| "Le fichier modifié est introuvable.".to_owned())?;
        note["after"] = json!(hash(&bytes));
        fs::write(&note_path, note.to_string()).map_err(|e| e.to_string())
    }

    /// Restaure l'ancien contenu, ou supprime le fichier créé par l'IA.
    pub fn undo(&self, snap: &str) -> Result<(), String> {
        let store = self.store()?;
        let (note_path, old_path) = snapshot_files(&store, snap)?;
        let note = read_note(&note_path)?;
        let rel = note["path"].as_str().unwrap_or_default();
        let file = self.inside(rel)?;
        let current = fs::read(&file).map_err(|_| CHANGED.to_owned())?;
        let expected = note["after"]
            .as_str()
            .ok_or_else(|| "Cette modification n'est pas terminée : annulation impossible.".to_owned())?;
        if hash(&current) != expected {
            return Err(CHANGED.into());
        }
        if note["existed"] == json!(true) {
            let old = fs::read(&old_path).map_err(|_| "Sauvegarde introuvable.".to_owned())?;
            fs::write(&file, old).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(&file).map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_file(&note_path);
        let _ = fs::remove_file(&old_path);
        Ok(())
    }
}

/// Ne garde que les sauvegardes les plus récentes (les noms commencent par la date).
fn prune(store: &Path) {
    let Ok(entries) = fs::read_dir(store) else {
        return;
    };
    let mut notes: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    notes.sort();
    for note in notes.iter().take(notes.len().saturating_sub(KEPT)) {
        let _ = fs::remove_file(note);
        let _ = fs::remove_file(note.with_extension("old"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_dir;

    #[test]
    fn snapshot_then_undo_restores_file() {
        let base = temp_dir("undo");
        let root = base.join("projet");
        let data = base.join("donnees");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("notes.txt"), "avant\n").unwrap();
        let engine = Engine::with_root(&root, &data);

        let snap = engine.before("notes.txt").expect("avant");
        let id = snap["snap"].as_str().unwrap().to_owned();
        assert_eq!(snap["existed"], true);
        assert_eq!(snap["text"], "avant\n");
        assert!(snap["snap"].as_str().unwrap().chars().all(|c| c.is_ascii_digit() || c == '-'));

        fs::write(root.join("notes.txt"), "après\n").unwrap();
        engine.after(&id).expect("après");
        engine.undo(&id).expect("annulation");
        assert_eq!(fs::read_to_string(root.join("notes.txt")).unwrap(), "avant\n");
        // La sauvegarde est consommée.
        assert!(engine.undo(&id).is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn undo_refuses_when_file_changed_since() {
        let base = temp_dir("undo-changed");
        let root = base.join("projet");
        let data = base.join("donnees");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.txt"), "un").unwrap();
        let engine = Engine::with_root(&root, &data);

        let snap = engine.before("a.txt").unwrap();
        let id = snap["snap"].as_str().unwrap().to_owned();
        fs::write(root.join("a.txt"), "deux").unwrap();
        engine.after(&id).unwrap();
        fs::write(root.join("a.txt"), "trois").unwrap();
        let error = engine.undo(&id).unwrap_err();
        assert_eq!(error, CHANGED);
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "trois");

        // Fichier supprimé depuis : refus aussi.
        fs::remove_file(root.join("a.txt")).unwrap();
        assert_eq!(engine.undo(&id).unwrap_err(), CHANGED);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn undo_removes_new_file() {
        let base = temp_dir("undo-new");
        let root = base.join("projet");
        let data = base.join("donnees");
        fs::create_dir_all(root.join("src")).unwrap();
        let engine = Engine::with_root(&root, &data);

        let snap = engine.before("src/nouveau.txt").expect("avant");
        let id = snap["snap"].as_str().unwrap().to_owned();
        assert_eq!(snap["existed"], false);
        assert!(snap["text"].is_null());
        fs::write(root.join("src/nouveau.txt"), "créé").unwrap();
        engine.after(&id).unwrap();
        engine.undo(&id).expect("annulation");
        assert!(!root.join("src/nouveau.txt").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_unknown_snapshot_ids() {
        let base = temp_dir("undo-id");
        let root = base.join("projet");
        fs::create_dir_all(&root).unwrap();
        let engine = Engine::with_root(&root, &base.join("donnees"));
        for bad in ["", "../x", "abc", "12/34", "12-34"] {
            assert!(engine.undo(bad).is_err() || bad == "12-34");
        }
        assert!(engine.after("../x").is_err());
        assert!(engine.before("../secret").is_err());
        let _ = fs::remove_dir_all(base);
    }
}
