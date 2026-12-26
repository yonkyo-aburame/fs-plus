//! Mode Work sur macOS : mêmes demandes que `loader/src/work.rs`, avec le socle `work-core`.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use work_core::Engine;

type Outcome<T> = Result<T, String>;

fn data_dir() -> Outcome<PathBuf> {
    crate::log::dir().ok_or_else(|| "Dossier de FS Plus introuvable.".to_owned())
}

fn push(value: Value) {
    crate::bridge::send("work", &value.to_string());
}

/// Demande de la page : `{"id":1,"op":"..."}`. Chaque demande reçoit une réponse.
pub fn run(message: &str) {
    let Ok(request) = serde_json::from_str::<Value>(message) else {
        return;
    };
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(|| perform(&request))
            .unwrap_or_else(|_| Err("Erreur interne.".to_owned()));
        push(match result {
            Ok(value) => json!({ "id": request["id"], "ok": true, "value": value }),
            Err(error) => json!({ "id": request["id"], "ok": false, "error": error }),
        });
    });
}

/// Le navigateur intégré n'existe que sous Windows pour l'instant.
pub fn browse(message: &str) {
    let Ok(request) = serde_json::from_str::<Value>(message) else {
        return;
    };
    push(json!({
           "id": request["id"],
    "ok": false,
           "error": "The built-in browser is only available on Windows for now.",
       }));
}

fn perform(request: &Value) -> Outcome<Value> {
    let text = |key: &str| request[key].as_str().unwrap_or_default();
    let done = |_| Value::Null;
    match request["op"].as_str().unwrap_or_default() {
        "term_write" => return write(text("text")).map(done),
        "term_stop" => {
            stop();
            return Ok(Value::Null);
        }
        "interrupt" => return Ok(json!(interrupt())),
        _ => {}
    }
    let engine = Engine::discover(&data_dir()?)?;
    match request["op"].as_str().unwrap_or_default() {
        "project" => Ok(engine.project()),
        "files" => Ok(json!(engine.files()?)),
        "read" => Ok(engine.read(text("path"))?["text"].take()),
        "changes" => Ok(json!(engine.changes()?)),
        "diff" => engine.diff(text("path")),
        "before" => engine.before(text("path")),
        "after" => engine.after(text("snap")).map(done),
        "undo" => engine.undo(text("snap")).map(done),
        "reveal" => engine.reveal(text("path")).map(done),
        "term_start" => {
            consent()?;
            start(engine.root()).map(done)
        }
        _ => Err("Demande inconnue.".to_owned()),
    }
}

/// Accord donné dans une fenêtre de macOS, qu'un script de la page ne peut pas valider,
/// une fois par ouverture de l'application.
fn consent() -> Outcome<()> {
    static ALLOWED: Mutex<bool> = Mutex::new(false);
    let mut allowed = ALLOWED.lock().map_err(|e| e.to_string())?;
    if !*allowed {
        *allowed = crate::control::dialog(
     "FS Plus",
     "Ouvrir le terminal du mode Work ?\n\nIl peut lancer n'importe quelle commande sur ce Mac.",
     "Ouvrir",
     "Refuser",
     "caution",
 );
    }
    if *allowed {
        Ok(())
    } else {
        Err("Terminal refusé.".into())
    }
}

// --- Terminal : la personne y tape elle-même, l'IA n'y écrit jamais ------------------------

struct Shell {
    child: Child,
    input: ChildStdin,
}

static SHELL: Mutex<Option<Shell>> = Mutex::new(None);

fn start(folder: &Path) -> Outcome<()> {
    let mut shell = SHELL.lock().map_err(|e| e.to_string())?;
    if let Some(open) = shell.as_mut() {
        if matches!(open.child.try_wait(), Ok(None)) {
            return Ok(());
        }
    }
    // Un groupe à part : fermer le terminal ferme aussi ce qu'il a lancé.
    let mut child = Command::new("/bin/sh")
        .current_dir(folder)
        .env("TERM", "dumb")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let input = child.stdin.take().ok_or("Terminal sans entrée.")?;
    if let Some(output) = child.stdout.take() {
        std::thread::spawn(move || relay(output));
    }
    if let Some(errors) = child.stderr.take() {
        std::thread::spawn(move || relay(errors));
    }
    push(json!({ "term": format!("{}\n", folder.display()) }));
    *shell = Some(Shell { child, input });
    Ok(())
}

fn write(text: &str) -> Outcome<()> {
    let mut shell = SHELL.lock().map_err(|e| e.to_string())?;
    let shell = shell.as_mut().ok_or("Le terminal est fermé.")?;
    let text = text.replace("\r\n", "\n");
    // Sans vrai terminal, sh ne répète pas la commande : on la montre nous-mêmes.
    push(json!({ "term": format!("$ {text}") }));
    shell
        .input
        .write_all(text.as_bytes())
        .and_then(|_| shell.input.flush())
        .map_err(|e| e.to_string())
}

fn stop() {
    let open = SHELL.lock().ok().and_then(|mut s| s.take());
    if let Some(mut open) = open {
        let group = format!("-{}", open.child.id());
        let _ = Command::new("/bin/kill")
            .args(["-9", "--", &group])
            .output();
        let _ = open.child.kill();
        let _ = open.child.wait();
    }
}

fn relay(mut source: impl Read) {
    let mut buffer = [0; 8192];
    let mut rest: Vec<u8> = Vec::new();
    while let Ok(size @ 1..) = source.read(&mut buffer) {
        rest.extend_from_slice(&buffer[..size]);
        // Un caractère accentué peut arriver en deux morceaux : le début attend la suite.
        let keep = match std::str::from_utf8(&rest) {
            Err(e) if e.error_len().is_none() => rest.len() - e.valid_up_to(),
            _ => 0,
        };
        let tail = rest.split_off(rest.len() - keep);
        let text = String::from_utf8_lossy(&rest).into_owned();
        rest = tail;
        if !text.is_empty() {
            push(json!({ "term": text }));
        }
    }
}

// --- Bouton Stop : commandes lancées par l'application pour l'IA ----------------------------

/// `(numéro, parent, programme)` de chaque ligne de `ps`.
fn processes(list: &str) -> Vec<(u32, u32, String)> {
    list.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let (id, parent) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
            Some((id, parent, parts.collect::<Vec<_>>().join(" ")))
        })
        .collect()
}

/// Terminaux enfants de l'application et tout ce qu'ils ont lancé, sauf le terminal de Work.
fn targets(all: &[(u32, u32, String)], app: u32, terminal: Option<u32>) -> Vec<u32> {
    let mut found: Vec<u32> = all
        .iter()
        .filter(|(id, parent, name)| {
            let name = name.rsplit('/').next().unwrap_or_default();
            *parent == app && Some(*id) != terminal && ["sh", "bash", "zsh"].contains(&name)
        })
        .map(|(id, _, _)| *id)
        .collect();
    let mut i = 0;
    while i < found.len() {
        let parent = found[i];
        for (id, from, _) in all {
            if *from == parent && !found.contains(id) {
                found.push(*id);
            }
        }
        i += 1;
    }
    found
}

fn interrupt() -> usize {
    let terminal = SHELL
        .lock()
        .ok()
        .and_then(|s| s.as_ref().map(|s| s.child.id()));
    let Ok(output) = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,comm="])
        .output()
    else {
        return 0;
    };
    let all = processes(&String::from_utf8_lossy(&output.stdout));
    let found = targets(&all, std::process::id(), terminal);
    for id in &found {
        let _ = Command::new("/bin/kill")
            .args(["-9", &id.to_string()])
            .output();
    }
    found.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_spares_the_terminal_and_other_apps() {
        let all = processes(
     " 10 1 /Applications/App\n 20 10 /bin/zsh\n 21 20 node\n 22 21 node\n 30 10 /bin/sh\n 31 30 vim\n 40 10 helper\n 50 1 /bin/zsh\n",
        );
        assert_eq!(targets(&all, 10, Some(30)), [20, 21, 22]);
    }
}
