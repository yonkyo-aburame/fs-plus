//! FS Plus pour FranceStudent IA sur macOS.
//!
//! Ce composant est chargé par dyld dans une copie de l'application officielle
//! (`DYLD_INSERT_LIBRARIES`). Il ajoute le script de la page à WKWebView et répond
//! aux messages de la page : verre, fond d'écran, boutons de fenêtre, raccourci
//! global et mises à jour. L'application installée n'est jamais modifiée.

mod bridge;
mod control;
mod guard;
mod live;
mod log;
mod native;
mod objc;
mod update;
mod work;

/// Point d'entrée du composant, exécuté au chargement de la bibliothèque.
#[used]
#[link_section = "__DATA,__mod_init_func"]
static INIT: extern "C" fn() = init;

extern "C" fn init() {
    if std::env::var_os("FS_PLUS_OFF").is_some() {
        return;
    }
    // Seule l'application FranceStudent IA est visée.
    let host = std::env::current_exe()
        .ok()
        .and_then(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
        })
        .unwrap_or_default();
    if !host.starts_with("francestudent-gpt") {
        return;
    }
    let _ = std::panic::catch_unwind(|| unsafe {
        crate::log::line("FS Plus chargé");
        if crate::guard::begin() {
            crate::bridge::install();
            crate::update::begin();
        }
    });
}
