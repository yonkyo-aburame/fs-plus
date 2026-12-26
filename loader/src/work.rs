//! Mode Work, côté Windows : dossier du projet, sauvegardes pour annuler, état Git, arrêt des commandes.
//!
//! Tout reste dans le dossier de travail choisi dans l'application. Les sauvegardes sont dans
//! `%LOCALAPPDATA%\FS Plus\work` ; seules les plus récentes sont gardées. Rien n'est envoyé.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::{env, fs};
use windows::core::w;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[cfg(test)]
#[path = "work_test.rs"]
mod work_test;

type Outcome<T> = Result<T, String>;

const NO_WINDOW: u32 = 0x0800_0000;
const BIGGEST: u64 = 5_000_000;
const SHOWN: usize = 200_000;
const KEPT: usize = 200;
const FILES: usize = 4000;
const SKIPPED: [&str; 6] = [
    "node_modules",
    "target",
    "dist",
    "build",
    "__pycache__",
    "venv",
];

/// Réponses qui attendent le fil de la fenêtre, seul autorisé à parler à la page.
static ANSWERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Demande de la page : `{"id":1,"op":"...",...}`. Chaque demande reçoit une réponse.
pub fn run(message: &str) {
    let Ok(request) = serde_json::from_str::<Value>(message) else {
        return;
    };
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(|| perform(&request))
            .unwrap_or_else(|_| Err("Erreur interne.".into()));
        let answer = match result {
            Ok(value) => json!({ "id": request["id"], "ok": true, "value": value }),
            Err(error) => json!({ "id": request["id"], "ok": false, "error": error }),
        };
        push(answer);
    });
}

/// Confie un message au fil de la fenêtre.
pub fn push(answer: Value) {
    if let Ok(mut answers) = ANSWERS.lock() {
        answers.push(answer.to_string());
    }
    crate::window::pc_answered();
}

pub fn answers() -> Vec<String> {
    ANSWERS
        .lock()
        .map(|mut a| std::mem::take(&mut *a))
        .unwrap_or_default()
}

fn perform(request: &Value) -> Outcome<Value> {
    let text = |key: &str| request[key].as_str().unwrap_or_default();
    match request["op"].as_str().unwrap_or_default() {
        "project" => project(),
        "files" => files(),
        "before" => before(text("path")),
        "after" => after(text("snap")),
        "undo" => undo(text("snap")),
        "read" => read(text("path")),
        "changes" => changes(),
        "diff" => diff(text("path")),
        "reveal" => reveal(text("path")),
        "term_start" => {
            consent()?;
            crate::terminal::start(&workspace()?).map(|_| Value::Null)
        }
        "term_write" => crate::terminal::write(text("text")).map(|_| Value::Null),
        "term_stop" => {
            crate::terminal::stop();
            Ok(Value::Null)
        }
        "interrupt" => Ok(json!(interrupt())),
        _ => Err("Demande inconnue.".into()),
    }
}

/// Le terminal exécute toute commande reçue de la page. L'accord se donne dans une fenêtre
/// Windows, qu'un script de la page ne peut pas valider, une fois par ouverture de l'application.
fn consent() -> Outcome<()> {
    static ALLOWED: Mutex<bool> = Mutex::new(false);
    let mut allowed = ALLOWED.lock().map_err(|e| e.to_string())?;
    if !*allowed {
        let answer = unsafe {
            MessageBoxW(
  Some(crate::window::handle()),
         w!("Ouvrir le terminal du mode Work ?\n\nIl peut lancer n'importe quelle commande sur ce PC."),
  w!("FS Plus"),
  MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
     )
        };
        *allowed = answer == IDYES;
    }
    if *allowed {
        Ok(())
    } else {
        Err("Terminal refusé.".into())
    }
}

fn failed(error: std::io::Error) -> String {
    error.to_string()
}

/// Dossier choisi dans Paramètres > Ordinateur, sans le préfixe `\\?\`.
fn workspace() -> Outcome<PathBuf> {
    let settings = PathBuf::from(env::var_os("APPDATA").ok_or("APPDATA absent")?)
        .join("org.francestudent.gpt")
        .join("client-tools.json");
    let settings = fs::read_to_string(settings).map_err(failed)?;
    let settings: Value = serde_json::from_str(&settings).map_err(|e| e.to_string())?;
    let folder = settings["workspace"].as_str().unwrap_or_default();
    let folder = PathBuf::from(folder.strip_prefix(r"\\?\").unwrap_or(folder));
    if folder.is_absolute() && folder.is_dir() {
        Ok(folder)
    } else {
        Err("Aucun dossier de travail choisi.".into())
    }
}

fn project() -> Outcome<Value> {
    let folder = workspace()?;
    let path = folder.display().to_string();
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    Ok(json!({ "name": name, "path": path }))
}

/// Chemin réel d'un fichier, refusé s'il sort du dossier de travail, même par un lien.
fn inside(path: &str) -> Outcome<PathBuf> {
    let root = workspace()?;
    let real_root = root.canonicalize().map_err(failed)?;
    let path = path.replace('/', "\\");
    if path.is_empty()
        || Path::new(&path)
            .components()
            .any(|c| c == Component::ParentDir)
    {
        return Err("Chemin refusé.".into());
    }
    let full = root.join(&path);
    let existing = full
        .ancestors()
        .find(|p| p.exists())
        .ok_or("Chemin introuvable.")?;
    if existing
        .canonicalize()
        .map_err(failed)?
        .starts_with(&real_root)
    {
        Ok(full)
    } else {
        Err("Ce fichier est hors du dossier de travail.".into())
    }
}

fn files() -> Outcome<Value> {
    let root = workspace()?;
    let mut folders = vec![root.clone()];
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !name.starts_with('.') && !SKIPPED.contains(&name.as_str()) {
                    folders.push(entry.path());
                }
            } else if kind.is_file() {
                if let Ok(path) = entry.path().strip_prefix(&root) {
                    found.push(path.to_string_lossy().replace('\\', "/"));
                }
                if found.len() >= FILES {
                    return Ok(json!(found));
                }
            }
        }
    }
    found.sort();
    Ok(json!(found))
}

fn store() -> Outcome<PathBuf> {
    let folder = crate::log::dir()
        .ok_or("Dossier de FS Plus introuvable.")?
        .join("work");
    fs::create_dir_all(&folder).map_err(failed)?;
    Ok(folder)
}

/// Fichiers d'une sauvegarde : description et ancien contenu.
fn snapshot(id: &str) -> Outcome<(PathBuf, PathBuf)> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err("Sauvegarde inconnue.".into());
    }
    let folder = store()?;
    Ok((
        folder.join(format!("{id}.json")),
        folder.join(format!("{id}.old")),
    ))
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Garde l'état d'un fichier juste avant que l'IA le modifie.
fn before(path: &str) -> Outcome<Value> {
    static SERIAL: AtomicU32 = AtomicU32::new(0);
    let file = inside(path)?;
    let old = if file.exists() {
        if fs::metadata(&file).map_err(failed)?.len() > BIGGEST {
            return Err("Fichier trop gros pour être sauvegardé.".into());
        }
        Some(fs::read(&file).map_err(failed)?)
    } else {
        None
    };
    let time = std::time::UNIX_EPOCH
        .elapsed()
        .map(|t| t.as_millis())
        .unwrap_or_default();
    let id = format!("{time:014}-{:06}", SERIAL.fetch_add(1, Relaxed));
    let (about, content) = snapshot(&id)?;
    if let Some(old) = &old {
        fs::write(content, old).map_err(failed)?;
    }
    let note = json!({ "path": file.to_string_lossy(), "existed": old.is_some() });
    fs::write(about, note.to_string()).map_err(failed)?;
    prune();
    let text = old
        .as_ref()
        .filter(|o| o.len() <= SHOWN)
        .and_then(|o| std::str::from_utf8(o).ok());
    Ok(json!({ "snap": id, "existed": old.is_some(), "text": text }))
}

/// Retient ce que l'IA a écrit : annuler ne doit jamais effacer un changement fait ensuite.
fn after(id: &str) -> Outcome<Value> {
    let (about, _) = snapshot(id)?;
    let mut note = read_note(&about)?;
    let file = inside(note["path"].as_str().unwrap_or_default())?;
    note["after"] = json!(hash(&fs::read(file).map_err(failed)?));
    fs::write(about, note.to_string()).map_err(failed)?;
    Ok(Value::Null)
}

fn read_note(about: &Path) -> Outcome<Value> {
    let note = fs::read_to_string(about).map_err(|_| "Cette sauvegarde n'existe plus.")?;
    serde_json::from_str(&note).map_err(|e| e.to_string())
}

fn undo(id: &str) -> Outcome<Value> {
    let (about, content) = snapshot(id)?;
    let note = read_note(&about)?;
    let file = inside(note["path"].as_str().unwrap_or_default())?;
    let now = fs::read(&file).map_err(failed)?;
    if note["after"].as_str() != Some(hash(&now).as_str()) {
        return Err(
            "Le fichier a changé depuis. Annule d'abord les modifications plus récentes.".into(),
        );
    }
    if note["existed"] == json!(true) {
        fs::write(&file, fs::read(&content).map_err(failed)?).map_err(failed)?;
    } else {
        fs::remove_file(&file).map_err(failed)?;
    }
    let _ = fs::remove_file(about);
    let _ = fs::remove_file(content);
    Ok(Value::Null)
}

/// Les noms commencent par la date : l'ordre alphabétique est celui du temps.
fn prune() {
    let Ok(entries) = store().and_then(|s| fs::read_dir(s).map_err(failed)) else {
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

/// Lecture seule, sans lancer les programmes qu'un dépôt peut déclarer dans ses réglages.
fn ask(args: &[&str]) -> Outcome<String> {
    let output = Command::new("git")
        .args(["-c", "core.fsmonitor=false", "--no-optional-locks"])
        .arg("--literal-pathspecs")
        .args(args)
        .current_dir(workspace()?)
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|_| "Git n'est pas installé.")?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(text.chars().take(SHOWN).collect())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Montre un fichier dans l'Explorateur, sans l'ouvrir.
fn reveal(path: &str) -> Outcome<Value> {
    let file = inside(path)?;
    if !file.exists() {
        return Err("Fichier introuvable.".into());
    }
    Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", file.display()))
        .spawn()
        .map_err(failed)?;
    Ok(Value::Null)
}

/// Texte d'un fichier du projet. `null` s'il est trop gros ou si ce n'est pas du texte.
fn read(path: &str) -> Outcome<Value> {
    let file = inside(path)?;
    if fs::metadata(&file).map_err(failed)?.len() > SHOWN as u64 {
        return Ok(Value::Null);
    }
    let bytes = fs::read(file).map_err(failed)?;
    let text = String::from_utf8(bytes).ok().filter(|t| !t.contains('\0'));
    Ok(json!(text))
}

/// Fichiers modifiés depuis le dernier commit, avec les lignes ajoutées et retirées.
fn changes() -> Outcome<Value> {
    let status = ask(&[
        "status",
        "--porcelain=v1",
        "-z",
        "--no-renames",
        "--untracked-files=all",
        "--",
        ".",
    ])?;
    let prefix = ask(&["rev-parse", "--show-prefix"])?;
    let prefix = prefix.trim_end_matches(['\r', '\n']);
    // Un dépôt sans commit n'a pas encore de HEAD.
    let counts = ask(&[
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
    ])
    .unwrap_or_default();
    let mut found = Vec::new();
    for line in status.split('\0') {
        let (Some(state), Some(path)) = (line.get(..2), line.get(3..)) else {
            continue;
        };
        let path = path.strip_prefix(prefix).unwrap_or(path);
        let count = counts.split('\0').find_map(|c| {
            let mut parts = c.splitn(3, '\t');
            let (added, removed) = (parts.next()?, parts.next()?);
            (parts.next()? == path)
                .then(|| (added.parse::<usize>().ok(), removed.parse::<usize>().ok()))
        });
        // Un nouveau fichier n'est pas encore compté par Git.
        let (added, removed) = count.unwrap_or_else(|| {
            let text = read(path).unwrap_or_default();
            (text.as_str().map(|t| t.lines().count()), Some(0))
        });
        let state = state.trim().chars().next().unwrap_or('M');
        let state = if state == '?' { 'U' } else { state };
        found.push(json!({
            "path": path, "state": state.to_string(), "added": added, "removed": removed,
        }));
    }
    Ok(json!(found))
}

/// Changements d'un seul fichier. Un nouveau fichier est montré en entier.
fn diff(path: &str) -> Outcome<Value> {
    inside(path)?;
    let text = ask(&[
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "HEAD",
        "--",
        path,
    ])
    .unwrap_or_default();
    if text.is_empty() {
        return Ok(json!({ "new": read(path)? }));
    }
    Ok(json!({ "diff": text }))
}

/// Arrête les terminaux lancés par l'application, avec leurs programmes.
fn interrupt() -> usize {
    let shells = shells();
    for id in &shells {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &id.to_string()])
            .creation_flags(NO_WINDOW)
            .output();
    }
    shells.len()
}

fn shells() -> Vec<u32> {
    let mut found = Vec::new();
    let terminal = crate::terminal::id();
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(list, &mut entry).is_ok();
        while more {
            if entry.th32ParentProcessID == std::process::id()
                && Some(entry.th32ProcessID) != terminal
            {
                let name = String::from_utf16_lossy(&entry.szExeFile).to_lowercase();
                let name = name.trim_end_matches('\0');
                if ["cmd.exe", "powershell.exe", "pwsh.exe"].contains(&name) {
                    found.push(entry.th32ProcessID);
                }
            }
            entry.szExeFile = [0; 260];
            more = Process32NextW(list, &mut entry).is_ok();
        }
        let _ = CloseHandle(list);
    }
    found
}
