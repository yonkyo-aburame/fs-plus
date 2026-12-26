//! Mode Work de FS Plus : socle natif partagé Windows/macOS.
//!
//! Tout reste dans le dossier de travail choisi dans l'application. Les sauvegardes
//! pour annuler sont dans `<données FS Plus>/work` ; rien n'est envoyé sur le réseau.

mod files;
mod git;
mod run;
mod snap;

use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::fs;

pub use run::{kill, spawn, StreamEvent};

/// Taille maximale lue pour un aperçu de fichier.
pub(crate) const TEXT_LIMIT: u64 = 262_144;
/// Taille maximale d'un contenu dans un différentiel.
pub(crate) const DIFF_LIMIT: usize = 200_000;
/// Taille maximale d'un fichier que l'on peut sauvegarder avant modification.
pub(crate) const SNAPSHOT_LIMIT: u64 = 5_000_000;

/// Dossier de travail du projet et dossier de données de FS Plus.
pub struct Engine {
    root: PathBuf,
    data: PathBuf,
}

fn no_workspace() -> String {
    "Aucun dossier de travail choisi. Choisis-en un dans Paramètres > Ordinateur de l'application.".into()
}

/// Chemin lisible : sans le préfixe `\\?\` que Windows ajoute aux chemins canoniques.
pub(crate) fn clean_display(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix("\\\\?\\").unwrap_or(&text).to_owned()
}

/// Fichier de réglages de l'application FranceStudent.
fn app_config() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")?;
        Some(
            PathBuf::from(base)
                .join("org.francestudent.gpt")
                .join("client-tools.json"),
        )
    }
    #[cfg(target_os = "macos")]
    {
        let base = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(base)
                .join("Library")
                .join("Application Support")
                .join("org.francestudent.gpt")
                .join("client-tools.json"),
        )
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        None
    }
}

/// Décode des octets en texte. `None` : contenu binaire (octet nul ou UTF-8 invalide).
/// Quand le contenu a été coupé à la taille maximale, un caractère incomplet à la fin
/// n'est pas pris pour du binaire.
pub(crate) fn text_of(bytes: &[u8], truncated: bool) -> Option<String> {
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_owned()),
        Err(e) if truncated && e.error_len().is_none() => {
            Some(String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned())
        }
        Err(_) => None,
    }
}

impl Engine {
    /// Lit le dossier de travail : choix propre à FS Plus s'il existe, sinon celui de
    /// l'application (Paramètres > Ordinateur).
    pub fn discover(data_dir: &Path) -> Result<Engine, String> {
        if let Ok(text) = fs::read_to_string(data_dir.join("work-project.txt")) {
            let chosen = text.trim();
            if !chosen.is_empty() {
                let folder = Path::new(chosen.strip_prefix("\\\\?\\").unwrap_or(chosen));
                if folder.is_absolute() && folder.is_dir() {
                    return Ok(Engine::with_root(folder, data_dir));
                }
            }
        }
        let config = app_config().ok_or_else(no_workspace)?;
        let text = fs::read_to_string(&config).map_err(|_| no_workspace())?;
        let settings: Value =
            serde_json::from_str(&text).map_err(|_| "Réglages de l'application illisibles.".to_owned())?;
        let folder = settings["workspace"].as_str().unwrap_or_default().trim();
        let folder = Path::new(folder.strip_prefix("\\\\?\\").unwrap_or(folder));
        if folder.is_absolute() && folder.is_dir() {
            Ok(Engine::with_root(folder, data_dir))
        } else {
            Err(no_workspace())
        }
    }

    /// Pour les tests : dossier imposé.
    pub fn with_root(root: &Path, data_dir: &Path) -> Engine {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        Engine {
            root,
            data: data_dir.to_path_buf(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Nom et chemin du dossier de travail.
    pub fn project(&self) -> Value {
        let path = clean_display(&self.root);
        let name = self
            .root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| path.clone());
        json!({ "name": name, "path": path })
    }

    /// Choisit un autre dossier de travail, mémorisé par FS Plus.
    pub fn set_project(&self, path: &str) -> Result<Value, String> {
        let raw = path.trim();
        let raw = raw.strip_prefix("\\\\?\\").unwrap_or(raw);
        if raw.is_empty() {
            return Err("Indique un dossier de travail.".into());
        }
        let folder = Path::new(raw);
        if !folder.is_absolute() || !folder.is_dir() {
            return Err("Ce dossier de travail n'existe pas.".into());
        }
        let folder = folder
            .canonicalize()
            .map_err(|e| format!("Dossier de travail illisible ({e})."))?;
        fs::create_dir_all(&self.data).map_err(|e| format!("Écriture impossible ({e})."))?;
        let shown = clean_display(&folder);
        fs::write(self.data.join("work-project.txt"), &shown)
            .map_err(|e| format!("Écriture impossible ({e})."))?;
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| shown.clone());
        Ok(json!({ "name": name, "path": shown }))
    }

    /// Chemin réel d'un fichier, refusé s'il sort du dossier de travail, même par un lien.
    pub(crate) fn inside(&self, path: &str) -> Result<PathBuf, String> {
        let raw = path.trim();
        if raw.is_empty() {
            return Err("Chemin refusé.".into());
        }
        if Path::new(raw).is_absolute() {
            return Err("Chemin refusé.".into());
        }
        let normalized = raw.replace('\\', "/");
        if normalized.starts_with('/') || normalized.starts_with("//") {
            return Err("Chemin refusé.".into());
        }
        let bytes = normalized.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
            return Err("Chemin refusé.".into());
        }
        let rel = Path::new(&normalized);
        if rel
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("Chemin refusé.".into());
        }
        let real_root = self
            .root
            .canonicalize()
            .map_err(|_| "Dossier de travail introuvable.".to_owned())?;
        let full = self.root.join(&normalized);
        let existing = full
            .ancestors()
            .find(|p| fs::symlink_metadata(p).is_ok())
            .ok_or("Chemin introuvable.")?;
        let real = existing
            .canonicalize()
            .map_err(|_| "Chemin introuvable.".to_owned())?;
        if real.starts_with(&real_root) {
            Ok(full)
        } else {
            Err("Ce fichier est hors du dossier de travail.".into())
        }
    }

    /// Montre le fichier dans l'explorateur (Explorateur Windows ou Finder).
    pub fn reveal(&self, path: &str) -> Result<(), String> {
        let file = self.inside(path)?;
        #[cfg(target_os = "windows")]
        {
            let arg = format!("/select,{}", clean_display(&file));
            std::process::Command::new("explorer")
                .arg(arg)
                .spawn()
                .map_err(|e| format!("Explorateur indisponible ({e})."))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("/usr/bin/open")
                .arg("-R")
                .arg(&file)
                .spawn()
                .map_err(|e| format!("Finder indisponible ({e})."))?;
            return Ok(());
        }
        #[allow(unreachable_code)]
        {
            let _ = file;
            Err("Non pris en charge sur ce système.".into())
        }
    }
}

#[cfg(test)]
pub(crate) fn temp_dir(tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SERIAL: AtomicU32 = AtomicU32::new(0);
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "work-core-{tag}-{}-{millis}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dossier temporaire");
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_and_choice() {
        let base = temp_dir("project");
        let first = base.join("premier");
        let second = base.join("second");
        fs::create_dir_all(first.join("src")).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::create_dir_all(base.join("donnees")).unwrap();

        let engine = Engine::with_root(&first, &base.join("donnees"));
        let project = engine.project();
        assert_eq!(project["name"], "premier");
        assert!(project["path"].as_str().unwrap().ends_with("premier"));

        // Un dossier choisi par FS Plus l'emporte au démarrage suivant.
        let chosen = engine
            .set_project(second.to_str().unwrap())
            .expect("choix valide");
        assert_eq!(chosen["name"], "second");
        let found = Engine::discover(&base.join("donnees")).expect("découverte");
        assert!(clean_display(found.root()).ends_with("second"));
        assert!(found.project()["path"].as_str().unwrap().ends_with("second"));

        assert!(engine.set_project("").is_err());
        assert!(engine.set_project("chemin/relatif").is_err());
        assert!(engine
            .set_project(base.join("absent").to_str().unwrap())
            .is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn refuses_paths_outside_workspace() {
        let base = temp_dir("inside");
        let root = base.join("projet");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/a.txt"), "a").unwrap();
        fs::write(base.join("secret.txt"), "secret").unwrap();
        let engine = Engine::with_root(&root, &base.join("donnees"));

        assert!(engine.inside("src/a.txt").is_ok());
        for bad in [
            "",
            "   ",
            "../secret.txt",
            "src/../../secret.txt",
            "/etc/passwd",
            "C:/Windows/win.ini",
            "C:\\Windows\\win.ini",
            "\\\\serveur\\partage\\fichier",
            "//serveur/partage",
        ] {
            assert!(engine.inside(bad).is_err(), "chemin accepté : {bad:?}");
        }
        // Composant vide « a//b » et dossier final restent dans le dossier.
        assert!(engine.inside("src//a.txt").is_ok());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlink_escape() {
        use std::os::unix::fs::symlink;
        let base = temp_dir("symlink");
        let root = base.join("projet");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(base.join("ailleurs")).unwrap();
        fs::write(base.join("ailleurs/data.txt"), "secret").unwrap();
        symlink(base.join("ailleurs"), root.join("lien")).unwrap();
        let engine = Engine::with_root(&root, &base.join("donnees"));
        assert!(engine.inside("lien/data.txt").is_err());
        assert!(engine.read("lien/data.txt").is_err());
        // Un lien vers l'intérieur du dossier reste permis.
        fs::write(root.join("vrai.txt"), "ok").unwrap();
        symlink(root.join("vrai.txt"), root.join("interne.txt")).unwrap();
        assert!(engine.inside("interne.txt").is_ok());
        let _ = fs::remove_dir_all(base);
    }
}
