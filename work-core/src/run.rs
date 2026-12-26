//! Commandes du terminal Work : lancement dans le dossier du projet, sortie en direct
//! et arrêt du processus avec ses enfants.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(unix)]
extern "C" {
    fn setsid() -> i32;
    #[link_name = "kill"]
    fn sys_kill(pid: i32, sig: i32) -> i32;
}

/// Événement envoyé pendant une commande.
pub enum StreamEvent {
    /// Morceaux de sortie (stdout et stderr), texte UTF-8.
    Data(String),
    /// Fin de la commande.
    Done {
        code: Option<i32>,
        killed: bool,
        duration_ms: u64,
    },
}

struct RunState {
    pid: u32,
    killed: AtomicBool,
}

fn running() -> &'static Mutex<HashMap<u32, Arc<RunState>>> {
    static RUNNING: OnceLock<Mutex<HashMap<u32, Arc<RunState>>>> = OnceLock::new();
    RUNNING.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Construit l'interpréteur de commandes du système.
fn shell(command: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd.exe");
        cmd.arg("/D");
        cmd.arg("/S");
        cmd.arg("/C");
        // Le texte est ajouté tel quel : les guillemets de la commande restent intacts.
        cmd.raw_arg(format!("\"chcp 65001>nul & {command}\""));
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(command);
        // Un groupe de processus à part : tuer le shell tue aussi ses enfants.
        unsafe {
            cmd.pre_exec(|| {
                setsid();
                Ok(())
            });
        }
        cmd
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = command;
        Command::new("sh")
    }
}

/// Décode les octets reçus sans couper un caractère accentué en deux.
fn decode(bytes: &mut Vec<u8>) -> String {
    let keep = match std::str::from_utf8(bytes) {
        Err(e) if e.error_len().is_none() => bytes.len() - e.valid_up_to(),
        _ => 0,
    };
    let rest = bytes.split_off(bytes.len() - keep);
    let text = String::from_utf8_lossy(bytes).into_owned();
    *bytes = rest;
    text
}

fn relay(
    mut source: impl Read + Send + 'static,
    sink: Arc<dyn Fn(StreamEvent) + Send + Sync>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        let mut rest: Vec<u8> = Vec::new();
        loop {
            match source.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(size) => {
                    rest.extend_from_slice(&buffer[..size]);
                    let text = decode(&mut rest);
                    if !text.is_empty() {
                        sink(StreamEvent::Data(text));
                    }
                }
            }
        }
        if !rest.is_empty() {
            let text = String::from_utf8_lossy(&rest).into_owned();
            if !text.is_empty() {
                sink(StreamEvent::Data(text));
            }
        }
    })
}

/// Lance `command` dans `root`. `id` est choisi par l'appelant et sert à `kill`.
pub fn spawn(
    root: &Path,
    command: &str,
    id: u32,
    sink: Box<dyn Fn(StreamEvent) + Send + Sync>,
) -> Result<(), String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("Commande vide.".into());
    }
    if command.chars().count() > 4000 {
        return Err("Commande trop longue (4000 caractères au plus).".into());
    }
    if !root.is_dir() {
        return Err("Dossier de travail introuvable.".into());
    }
    let mut cmd = shell(command);
    cmd.current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let started = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Lancement impossible ({e})."))?;
    let pid = child.id();
    let out = child.stdout.take();
    let err = child.stderr.take();
    let sink: Arc<dyn Fn(StreamEvent) + Send + Sync> = Arc::from(sink);
    let state = Arc::new(RunState {
        pid,
        killed: AtomicBool::new(false),
    });
    running()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, state.clone());
    let readers = [
        out.map(|source| relay(source, sink.clone())),
        err.map(|source| relay(source, sink.clone())),
    ];
    let done_sink = sink.clone();
    std::thread::spawn(move || {
        let status = child.wait();
        // Toute la sortie part avant la fin.
        for reader in readers.into_iter().flatten() {
            let _ = reader.join();
        }
        running()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
        let code = status.ok().and_then(|s| s.code());
        done_sink(StreamEvent::Done {
            code,
            killed: state.killed.load(Ordering::SeqCst),
            duration_ms: started.elapsed().as_millis() as u64,
        });
    });
    Ok(())
}

/// Tue la commande et ses enfants. Vrai si elle tournait encore.
pub fn kill(id: u32) -> bool {
    let state = running()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .cloned();
    let Some(state) = state else {
        return false;
    };
    state.killed.store(true, Ordering::SeqCst);
    let pid = state.pid;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    #[cfg(unix)]
    {
        // Le processus est chef de son groupe (setsid) : on tue tout le groupe.
        unsafe {
            sys_kill(-(pid as i32), 9);
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = pid;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_dir;
    use std::sync::mpsc;
    use std::time::Duration;

    fn echo_command() -> &'static str {
        #[cfg(windows)]
        {
            "echo bonjour"
        }
        #[cfg(not(windows))]
        {
            "echo bonjour"
        }
    }

    #[test]
    fn runs_command_and_streams_output() {
        let base = temp_dir("run");
        let sink_tx = std::sync::Arc::new(std::sync::Mutex::new(None::<mpsc::Sender<StreamEvent>>));
        let (tx, rx) = mpsc::channel::<StreamEvent>();
        *sink_tx.lock().unwrap() = Some(tx);
        let sender = sink_tx.clone();
        let sink = Box::new(move |event: StreamEvent| {
            if let Some(tx) = sender.lock().unwrap().as_ref() {
                let _ = tx.send(event);
            }
        });
        spawn(&base, echo_command(), 1, sink).expect("lancement");
        let mut text = String::new();
        let mut done = None;
        let limit = Instant::now() + Duration::from_secs(8);
        while Instant::now() < limit {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(StreamEvent::Data(part)) => text.push_str(&part),
                Ok(StreamEvent::Done { code, killed, .. }) => {
                    done = Some((code, killed));
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let (code, killed) = done.expect("fin de commande");
        assert_eq!(code, Some(0));
        assert!(!killed);
        assert!(text.contains("bonjour"), "sortie : {text:?}");
        assert!(!kill(1));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn kills_long_command() {
        let base = temp_dir("kill");
        let (tx, rx) = mpsc::channel::<StreamEvent>();
        let sender = std::sync::Arc::new(std::sync::Mutex::new(Some(tx)));
        let clone = sender.clone();
        let sink = Box::new(move |event: StreamEvent| {
            if let Some(tx) = clone.lock().unwrap().as_ref() {
                let _ = tx.send(event);
            }
        });
        #[cfg(windows)]
        let command = "ping -n 20 127.0.0.1 >nul";
        #[cfg(not(windows))]
        let command = "sleep 20";
        spawn(&base, command, 7, sink).expect("lancement");
        std::thread::sleep(Duration::from_millis(250));
        assert!(kill(7));
        let mut done = None;
        let limit = Instant::now() + Duration::from_secs(8);
        while Instant::now() < limit {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(StreamEvent::Done { code, killed, .. }) => {
                    done = Some((code, killed));
                    break;
                }
                Ok(StreamEvent::Data(_)) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if done.is_some() {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let (_, killed) = done.expect("fin après arrêt");
        assert!(killed, "la commande doit être marquée arrêtée");
        assert!(!kill(7));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_empty_or_long_commands() {
        let base = temp_dir("run-bad");
        let sink = Box::new(|_| {});
        assert!(spawn(&base, "   ", 9, sink).is_err());
        assert!(spawn(&base, &"x".repeat(4001), 9, Box::new(|_| {})).is_err());
        assert!(spawn(&base.join("absent"), "echo x", 9, Box::new(|_| {})).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
