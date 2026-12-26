//! Contrôle du PC par l'IA sur macOS, désactivé par défaut.
//!
//! L'IA lance `fsplus ...` avec `run_command`, l'outil de l'application. La page transmet la
//! commande ici : souris, clavier, puis capture d'écran. Rien n'est ouvert sur le réseau.
//! Échap deux fois de suite arrête tout.

mod commands;
pub mod desk;
mod elements;
pub mod escape;
mod ffi;
pub mod input;
mod keys;

use std::process::{Command, Stdio};
use std::sync::Mutex;

type Outcome<T> = Result<T, String>;

const STOPPED: &str = "PC control is off: the user stopped it or did not switch it on. \
    Do not retry. Tell them it is in Settings > PC control (Contrôle du PC).";

/// `off`, `asking`, `ready` ou `stopped`.
static STATUS: Mutex<&str> = Mutex::new("off");

pub use escape::own_escape;

/// État, pour la page.
pub fn status() -> &'static str {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_status(status: &'static str) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = status;
}

/// Prévient la page : `<état>|<confirmation>`.
fn publish() {
    crate::bridge::send(
        "control",
        &format!("{}|{}", status(), confirm_on() as u8),
    );
}

/// Envoie l'état courant à la page.
pub fn send_state() {
    publish();
}

fn set(status: &'static str) {
    set_status(status);
    publish();
}

/// L'IA a le droit d'agir.
fn allowed() -> Outcome<()> {
    if status() == "ready" {
        Ok(())
    } else {
        Err(STOPPED.into())
    }
}

/// Fichier présent tant que l'interrupteur est allumé.
fn marker() -> Option<std::path::PathBuf> {
    Some(crate::log::dir()?.join("control-on"))
}

/// La page est prête : reprend si l'interrupteur était allumé.
pub fn begin() {
    if status() == "off" && marker().is_some_and(|f| f.exists()) {
        start();
    }
}

fn start() {
    escape::start();
    crate::log::line("contrôle du PC prêt");
    set("ready");
}

/// Fichier présent tant que la personne veut confirmer chaque geste.
fn confirm_marker() -> Option<std::path::PathBuf> {
    Some(crate::log::dir()?.join("confirm-on"))
}

/// Vrai si chaque clic et chaque frappe doivent être acceptés par la personne.
pub fn confirm_on() -> bool {
    confirm_marker().is_some_and(|f| f.exists())
}

/// Allume ou éteint la confirmation. Modifiable même contrôle éteint.
pub fn set_confirm(on: bool) {
    if let Some(file) = confirm_marker() {
        let _ = if on {
            std::fs::write(file, "")
        } else {
            std::fs::remove_file(file)
        };
    }
    publish();
}

// --- Boîtes de dialogue macOS (osascript) -------------------------------------------------

/// Texte pour une chaîne AppleScript entre guillemets.
fn osa_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for (i, part) in text.split('\n').enumerate() {
        if i > 0 {
            out.push_str("\" & linefeed & \"");
        }
        for c in part.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\r' => {}
                _ => out.push(c),
            }
        }
    }
    out
}

/// Boîte de dialogue du système, affichée par osascript. Vrai si `ok` est choisi.
pub fn dialog(title: &str, text: &str, ok: &str, cancel: &str, icon: &str) -> bool {
    let script = format!(
        "display dialog \"{}\" with title \"{}\" buttons {{\"{}\", \"{}\"}} default button \"{}\" cancel button \"{}\" with icon {}",
        osa_quote(text),
        osa_quote(title),
        osa_quote(cancel),
        osa_quote(ok),
        osa_quote(cancel),
        osa_quote(cancel),
        icon
    );
    let output = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&script)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .contains(&format!("button returned:{ok}")),
        _ => false,
    }
}

/// Demande à macOS les deux autorisations nécessaires : Accessibilité et Enregistrement
/// de l'écran.
fn request_permissions() {
    elements::request_trust();
    if !desk::screen_access() {
        desk::request_screen_access();
    }
}

/// Demande l'accord de la personne avant une action. La question est posée par macOS :
/// un script de la page ne peut pas répondre à sa place. Vrai seulement si elle accepte.
pub fn confirm(description: &str) -> bool {
    if allowed().is_err() {
        return false;
    }
    let text = format!(
        "L'IA veut :\n{description}\n\nThe AI wants to:\n{description}\n\nAutoriser ? / Allow?"
    );
    let yes = dialog("FS Plus", &text, "Autoriser", "Refuser", "caution");
    // Arrêt demandé pendant la question : rien n'est fait.
    yes && allowed().is_ok()
}

/// Demandé depuis la page. L'accord est donné dans une fenêtre du système : un script de
/// la page ne peut pas répondre à la place de la personne.
pub fn ask() {
    if ["asking", "ready"].contains(&status()) {
        return publish();
    }
    set("asking");
    std::thread::spawn(|| {
        let text = "Autoriser les IA de France Student à contrôler ce Mac ?\n\n\
Quand tu le demandes dans une conversation, l'IA voit l'écran et utilise la souris et le clavier, \
sans demander d'accord à chaque étape, même si l'application demande d'habitude de valider chaque \
commande. Elle peut se tromper : garde un œil sur l'écran et ferme ce qui est privé.\n\n\
Les captures sont envoyées à France Student et au fournisseur du modèle. Elles sont prévues pour \
s'effacer de tes fichiers après un jour.\n\n\
macOS va demander deux autorisations dans Réglages Système > Confidentialité et sécurité : \
Accessibilité, et Enregistrement de l'écran. Sans elles, l'IA ne peut ni agir ni voir l'écran.\n\n\
Pour tout arrêter : touche Échap deux fois de suite, ou l'interrupteur.";
        let yes = dialog("FS Plus", text, "Autoriser", "Refuser", "caution");
        if status() != "asking" {
            return;
        }
        if yes {
            if let Some(file) = marker() {
                let _ = std::fs::write(file, "");
            }
            request_permissions();
            start();
        } else {
            set("off");
        }
    });
}

/// Arrêt immédiat, y compris au milieu d'un geste.
pub fn stop(status: &'static str) {
    if let Some(file) = marker() {
        let _ = std::fs::remove_file(file);
    }
    set(status);
    crate::log::line("contrôle du PC arrêté");
}

/// Commande de la page : `numéro|fsplus ...`. Chaque commande reçoit une réponse.
pub fn run(message: &str) {
    let Some((id, command)) = message.split_once('|') else {
        return;
    };
    let Ok(id) = id.parse::<u32>() else {
        return;
    };
    let command = command.to_owned();
    std::thread::spawn(move || {
        let answer = std::panic::catch_unwind(|| commands::run(&command))
            .unwrap_or_else(|_| commands::Answer::failed("Internal error in this command."));
        let answer = serde_json::json!({
            "id": id,
            "ok": answer.ok,
            "text": answer.text,
            "image": answer.image.map(|i| base64(&i)),
        });
        crate::bridge::send("pc", &answer.to_string());
    });
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let at = |i: usize| *c.get(i).unwrap_or(&0) as u32;
        let n = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            let letter = ABC[(n >> (18 - 6 * i)) as usize & 63] as char;
            out.push(if i <= c.len() { letter } else { '=' });
        }
    }
    out
}
