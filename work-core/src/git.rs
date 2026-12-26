//! État Git du dossier de travail : fichiers modifiés et contenu avant/après.

use super::{text_of, Engine, DIFF_LIMIT};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

/// Taille maximale de la sortie texte d'une commande Git.
const OUTPUT_LIMIT: usize = 400_000;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn git_command(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args([
            "-c",
            "core.fsmonitor=false",
            "--no-optional-locks",
            "--literal-pathspecs",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Lance Git en lecture seule et renvoie sa sortie texte.
fn ask(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = git_command(root, args)
        .output()
        .map_err(|_| "Git n'est pas installé.".to_owned())?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(text.chars().take(OUTPUT_LIMIT).collect())
    } else {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(if error.is_empty() {
            "Git a échoué.".into()
        } else {
            error
        })
    }
}

fn read_limited(file: &Path, limit: usize) -> Option<(Vec<u8>, bool)> {
    let handle = fs::File::open(file).ok()?;
    let mut bytes = Vec::new();
    handle.take(limit as u64 + 1).read_to_end(&mut bytes).ok()?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    Some((bytes, truncated))
}

impl Engine {
    /// Fichiers modifiés depuis le dernier commit (`state` : M, A, U, D…).
    pub fn changes(&self) -> Result<Vec<Value>, String> {
        if !self.root.is_dir() {
            return Err("Dossier de travail introuvable.".into());
        }
        let status = ask(
            &self.root,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--no-renames",
                "--untracked-files=all",
                "--",
                ".",
            ],
        )?;
        let prefix = ask(&self.root, &["rev-parse", "--show-prefix"]).unwrap_or_default();
        let prefix = prefix.trim_end_matches(['\r', '\n']).to_owned();
        // Un dépôt sans commit n'a pas encore de HEAD.
        let counts = ask(
            &self.root,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
                "--relative",
                "--numstat",
                "-z",
                "HEAD",
                "--",
                ".",
            ],
        )
        .unwrap_or_default();
        let mut found = Vec::new();
        for line in status.split('\0') {
            if line.len() < 4 {
                continue;
            }
            let code = line.get(..2).unwrap_or("");
            let Some(first) = code.trim().chars().next() else {
                continue;
            };
            let mut path = &line[3..];
            if !prefix.is_empty() {
                if let Some(rest) = path.strip_prefix(prefix.as_str()) {
                    path = rest;
                }
            }
            let state = if first == '?' { 'U' } else { first };
            let count = counts.split('\0').find_map(|entry| {
                let mut parts = entry.splitn(3, '\t');
                let added = parts.next()?;
                let removed = parts.next()?;
                let name = parts.next()?;
                (name == path).then(|| (added.parse::<usize>().ok(), removed.parse::<usize>().ok()))
            });
            // Un nouveau fichier n'est pas encore compté par Git.
            let (added, removed) = count.unwrap_or_else(|| {
                let lines = self
                    .read(path)
                    .ok()
                    .and_then(|value| value["text"].as_str().map(|t| t.lines().count()));
                (lines, Some(0))
            });
            found.push(json!({
                "path": path,
                "state": state.to_string(),
                "added": added,
                "removed": removed,
            }));
        }
        Ok(found)
    }

    /// Contenu avant (HEAD) et après (fichier actuel) d'un fichier du projet.
    pub fn diff(&self, path: &str) -> Result<Value, String> {
        let file = self.inside(path)?;
        if file.is_dir() {
            return Err("Ce chemin est un dossier, pas un fichier.".into());
        }
        let rel = path.trim().replace('\\', "/");
        let prefix = ask(&self.root, &["rev-parse", "--show-prefix"]).unwrap_or_default();
        let prefix = prefix.trim_end_matches(['\r', '\n']).to_owned();
        let spec = format!("HEAD:{prefix}{rel}");
        let before_raw = git_command(&self.root, &["show", &spec])
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| {
                let mut bytes = out.stdout;
                let truncated = bytes.len() > DIFF_LIMIT;
                bytes.truncate(DIFF_LIMIT);
                (bytes, truncated)
            });
        let after_raw = read_limited(&file, DIFF_LIMIT);

        let (mut before, mut after) = (None, None);
        let (mut truncated, mut binary) = (false, false);
        if let Some((bytes, cut)) = before_raw {
            truncated |= cut;
            match text_of(&bytes, cut) {
                Some(text) => before = Some(text),
                None => binary = true,
            }
        }
        if let Some((bytes, cut)) = after_raw {
            truncated |= cut;
            match text_of(&bytes, cut) {
                Some(text) => after = Some(text),
                None => binary = true,
            }
        }
        if binary {
            before = None;
            after = None;
        }
        Ok(json!({
            "path": rel,
            "before": before,
            "after": after,
            "binary": binary,
            "truncated": truncated,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_dir;

    fn git_ok(root: &Path, args: &[&str]) -> bool {
        Command::new("git")
            .current_dir(root)
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    #[test]
    fn changes_and_diff_in_repository() {
        if !git_ok(Path::new("."), &["--version"]) {
            return; // Git absent : test ignoré.
        }
        let base = temp_dir("git");
        let root = base.join("projet");
        fs::create_dir_all(&root).unwrap();
        assert!(git_ok(&root, &["init", "-q"]));
        assert!(git_ok(&root, &["config", "user.name", "Test"]));
        assert!(git_ok(&root, &["config", "user.email", "test@example.org"]));
        fs::write(root.join("a.txt"), "un\n").unwrap();
        assert!(git_ok(&root, &["add", "a.txt"]));
        assert!(git_ok(&root, &["commit", "-q", "-m", "initial"]));

        fs::write(root.join("a.txt"), "un\ndeux\n").unwrap();
        fs::write(root.join("b.txt"), "nouveau\nligne\n").unwrap();
        let engine = Engine::with_root(&root, &base.join("donnees"));

        let changes = engine.changes().expect("changements");
        let find = |name: &str| {
            changes
                .iter()
                .find(|item| item["path"] == name)
                .cloned()
                .unwrap_or_else(|| panic!("fichier absent : {name} ({changes:?})"))
        };
        let a = find("a.txt");
        assert_eq!(a["state"], "M");
        assert_eq!(a["added"], 1);
        assert_eq!(a["removed"], 0);
        let b = find("b.txt");
        assert_eq!(b["state"], "U");
        assert_eq!(b["added"], 2);
        assert_eq!(b["removed"], 0);

        let diff = engine.diff("a.txt").expect("diff");
        assert_eq!(diff["before"], "un\n");
        assert_eq!(diff["after"], "un\ndeux\n");
        assert_eq!(diff["binary"], false);
        let diff_b = engine.diff("b.txt").expect("diff nouveau");
        assert!(diff_b["before"].is_null());
        assert_eq!(diff_b["after"], "nouveau\nligne\n");

        // Hors dépôt Git : changes échoue proprement.
        let other = base.join("hors-git");
        fs::create_dir_all(&other).unwrap();
        let outside = Engine::with_root(&other, &base.join("donnees"));
        assert!(outside.changes().is_err());
        let _ = fs::remove_dir_all(base);
    }
}
