//! Sécurité : après trois démarrages sans page prête, l'addon se met de côté.
//! Il se réactive en supprimant le fichier `starts`, ou en réinstallant l'addon.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::{fs, path::PathBuf};

static ASIDE: AtomicBool = AtomicBool::new(false);

const LIMIT: u32 = 3;

fn file() -> Option<PathBuf> {
    Some(crate::log::dir()?.join("starts"))
}

/// À appeler avant de toucher à la page. `false` : ne rien faire.
pub fn begin() -> bool {
    let Some(file) = file() else {
        return true;
    };
    let count = fs::read_to_string(&file)
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0u32);
    if count >= LIMIT {
        ASIDE.store(true, Relaxed);
        crate::log::line("addon mis de côté après trois démarrages sans page prête");
        return false;
    }
    let _ = fs::write(file, (count + 1).to_string());
    true
}

/// L'addon s'est mis de côté pour cette fois.
#[allow(dead_code)]
pub fn aside() -> bool {
    ASIDE.load(Relaxed)
}

pub fn ready() {
    if let Some(file) = file() {
        let _ = fs::remove_file(file);
    }
}
