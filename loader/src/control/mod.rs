//! Contrôle du PC par l'IA, désactivé par défaut.
//!
//! L'IA lance `fsplus ...` avec `run_command`, l'outil de l'application. La page transmet la
//! commande ici : souris, clavier, puis capture d'écran. Rien n'est ouvert sur le réseau.
//! Échap deux fois de suite arrête tout.

mod banner;
mod commands;
mod desk;
mod elements;
mod input;
mod ring;

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::sync::{Mutex, Once};
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

type Outcome<T> = Result<T, String>;

const STOPPED: &str = "PC control is off: the user stopped it or did not switch it on. \
    Do not retry. Tell them it is in Settings > PC control (Contrôle du PC).";

/// `off`, `asking`, `ready` ou `stopped`.
static STATUS: Mutex<&str> = Mutex::new("off");
/// Réponses qui attendent le fil de la fenêtre, seul autorisé à parler à la page.
static ANSWERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// État, pour la page.
pub fn status() -> &'static str {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner())
}

fn set(status: &'static str) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = status;
    crate::window::control_changed();
}

/// Tâche arrêtée par la personne, jusqu'à son prochain message. Le contrôle reste activé.
static PAUSED: AtomicBool = AtomicBool::new(false);

const INTERRUPTED: &str = "The user pressed Stop: end this task now. Do not retry and do not \
    control the PC in another way. PC control stays on and works again after their next message.";

/// Bouton Arrêter ou Échap deux fois : interrompt la tâche sans désactiver le contrôle.
fn pause() {
    PAUSED.store(true, SeqCst);
    ring::rest();
    crate::log::line("tâche du contrôle du PC interrompue");
}

/// Nouveau message de la personne : l'IA peut de nouveau agir.
pub fn resume() {
    PAUSED.store(false, SeqCst);
}

/// L'IA a le droit d'agir.
fn allowed() -> Outcome<()> {
    if PAUSED.load(SeqCst) {
        Err(INTERRUPTED.into())
    } else if status() == "ready" {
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
    if let Some(speed) = speed_file().and_then(|f| std::fs::read_to_string(f).ok()) {
        SPEED.store(speed.trim().parse().unwrap_or(1).min(2), SeqCst);
    }
    // Rend la souris si l'application s'est fermée brutalement pendant qu'elle était masquée.
    if !ring::active() {
        ring::restore_mouse();
    }
    if status() == "off" && marker().is_some_and(|f| f.exists()) {
        start();
    }
}

fn start() {
    static RING: Once = Once::new();
    RING.call_once(ring::start);
    static BANNER: Once = Once::new();
    BANNER.call_once(banner::start);
    resume();
    crate::log::line("contrôle du PC prêt");
    set("ready");
}

/// Vitesse des gestes : 0 lente, 1 normale, 2 rapide.
static SPEED: AtomicU8 = AtomicU8::new(1);

pub fn speed() -> u8 {
    SPEED.load(SeqCst)
}

fn speed_file() -> Option<std::path::PathBuf> {
    Some(crate::log::dir()?.join("control-speed"))
}

/// Choisie dans les réglages, gardée d'un lancement à l'autre.
pub fn set_speed(speed: u8) {
    SPEED.store(speed.min(2), SeqCst);
    if let Some(file) = speed_file() {
 let _ = std::fs::write(file, speed.min(2).to_string());
    }
    crate::window::control_changed();
}

/// Attente entre deux gestes, allongée ou raccourcie selon la vitesse.
fn pause_between(millis: u64) {
    let percent = [250, 100, 35][speed() as usize];
    std::thread::sleep(std::time::Duration::from_micros(millis * percent * 10));
}

/// L'application se ferme : la souris de Windows est rendue.
pub fn close() {
    ring::restore_mouse();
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
    crate::window::control_changed();
}

/// Demande l'accord de la personne avant une action. La question est posée par Windows :
/// un script de la page ne peut pas répondre à sa place. Vrai seulement si elle accepte.
pub fn confirm(description: &str) -> bool {
    if allowed().is_err() {
        return false;
    }
    let text = format!(
        "L'IA veut :\n{description}\n\nThe AI wants to:\n{description}\n\nAutoriser ? / Allow?"
    );
    let style = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST;
    let title = windows::core::HSTRING::from("FS Plus");
    let yes = unsafe { MessageBoxW(None, &windows::core::HSTRING::from(text), &title, style) } == IDYES;
    // Arrêt demandé pendant la question : rien n'est fait.
    yes && allowed().is_ok()
}

/// Demandé depuis la page. L'accord est donné dans une fenêtre de Windows : un script de la page
/// ne peut pas répondre à la place de la personne.
pub fn ask(window: HWND) {
    if ["asking", "ready"].contains(&status()) {
        return crate::window::control_changed();
    }
    set("asking");
    let window = window.0 as isize;
    std::thread::spawn(move || {
        let text = w!("Autoriser les IA de France Student à contrôler ce PC ?\n\n\
      Quand tu le demandes dans une conversation, l'IA voit l'écran et utilise la souris \
      et le clavier, sans demander d'accord à chaque étape, même si l'application demande \
      d'habitude de valider chaque commande. Elle peut se tromper : garde \
      un œil sur l'écran et ferme ce qui est privé.\n\n\
      Les captures sont envoyées à France Student et au fournisseur du modèle. Elles sont \
      prévues pour s'effacer de tes fichiers après un jour.\n\n\
      Pour arrêter une tâche : touche Échap deux fois de suite. Pour désactiver : l'interrupteur.");
        let style = MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND;
        let owner = HWND(window as *mut _);
        let yes = unsafe { MessageBoxW(Some(owner), text, w!("FS Plus"), style) } == IDYES;
        if status() != "asking" {
            return;
        }
        if yes {
            if let Some(file) = marker() {
                let _ = std::fs::write(file, "");
            }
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
        let answer = std::panic::catch_unwind(|| {
            let _working = ring::Working::new();
            commands::run(&command)
        })
        .unwrap_or_else(|_| commands::Answer::failed("Internal error in this command."));
        let answer = serde_json::json!({
        "id": id,
        "ok": answer.ok,
        "text": answer.text,
               "image": answer.image.map(|i| crate::live::base64(&i)),
           });
        if let Ok(mut answers) = ANSWERS.lock() {
            answers.push(answer.to_string());
        }
        crate::window::pc_answered();
    });
}

/// Réponses à transmettre à la page.
pub fn answers() -> Vec<String> {
    ANSWERS
        .lock()
        .map(|mut a| std::mem::take(&mut *a))
        .unwrap_or_default()
}
