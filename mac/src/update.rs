//! Mises à jour de l'addon sur macOS, cherchées à chaque démarrage de l'application.
//!
//! Même principe que sur Windows : l'annonce `fs-plus-mac.txt` est lue et signée, puis
//! le fichier `fsplus.dylib` n'est téléchargé et installé qu'après l'accord de la
//! personne, s'il correspond à l'empreinte affichée, et jamais pour une version plus
//! ancienne. Les téléchargements passent par `curl`, fourni avec macOS.

use core::ffi::{c_char, c_int, c_void};
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::{fs, path::PathBuf, sync::Mutex, time::Duration};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Adresse du dossier qui contient l'annonce.
const URL: &str = include_str!("../../loader/update-url.txt");
/// Clé publique, seule capable de valider une version.
const KEY: &str = include_str!("../../loader/release.pub");
const FILE: &str = "fsplus.dylib";
const MANIFEST: &str = "fs-plus-mac.txt";
const DOMAIN: &str = "fs-plus-mac";
const MAX_SIZE: usize = 30 << 20;

type Outcome<T> = Result<T, String>;

/// Version proposée, telle que signée.
#[derive(Clone)]
struct Offer {
    version: String,
    hash: String,
    /// Page qui présente les changements et le code.
    page: String,
    /// Corps de la release GitHub, facultatif, pour la carte de mise à jour.
    notes: String,
}

static OFFER: Mutex<Option<Offer>> = Mutex::new(None);
static STATUS: Mutex<&str> = Mutex::new("");
static BUSY: AtomicBool = AtomicBool::new(false);

fn url() -> String {
    URL.trim().trim_end_matches('/').to_owned()
}

fn data(name: &str) -> Option<PathBuf> {
    Some(crate::log::dir()?.join(name))
}

/// Recherche au démarrage, activée sauf choix contraire.
fn auto() -> bool {
    !data("no-update").is_some_and(|f| f.exists())
}

pub fn set_auto(on: bool) {
    if let Some(file) = data("no-update") {
        let _ = if on {
            fs::remove_file(file)
        } else {
            fs::write(file, "")
        };
    }
    changed();
}

/// Les versions alpha sont proposées, sauf si la personne a choisi le canal stable.
pub fn alpha_channel() -> bool {
    !data("stable-only").is_some_and(|f| f.exists())
}

pub fn set_alpha(on: bool) {
    if let Some(file) = data("stable-only") {
        let _ = if on {
            fs::remove_file(file)
        } else {
            fs::write(file, "")
        };
    }
    // Une version alpha déjà proposée n'a plus lieu d'être sur le canal stable.
    let stale = !on
        && offer().is_some_and(|o| o.version.contains('-'))
        && matches!(status(), "available" | "skipped" | "failed");
    if stale {
        if let Ok(mut current) = OFFER.lock() {
            *current = None;
        }
        set(if url().is_empty() { "unset" } else { "current" });
        return;
    }
    changed();
}

fn offer() -> Option<Offer> {
    OFFER.lock().ok()?.clone()
}

fn status() -> &'static str {
    STATUS.lock().map_or("", |s| *s)
}

/// `recherche|version|état|nouvelle version|empreinte|canal alpha|notes`, pour la page.
pub fn describe() -> String {
    let (new, hash, notes) = offer()
        .map(|o| (o.version, o.hash, o.notes))
        .unwrap_or_default();
    format!(
        "{}|{VERSION}|{}|{new}|{hash}|{}|{notes}",
        auto() as u8,
        status(),
        alpha_channel() as u8
    )
}

fn changed() {
    crate::bridge::send("update", &describe());
}

fn set(status: &'static str) {
    if let Ok(mut current) = STATUS.lock() {
        *current = status;
    }
    changed();
}

/// Au démarrage de l'application.
pub fn begin() {
    if let Some(old) = dylib_path().map(|f| f.with_extension("dylib.old")) {
        let _ = fs::remove_file(old);
    }
    if auto() {
        check(Duration::from_secs(3), false);
    }
}

/// Travail en arrière-plan, un seul à la fois. `work` renvoie l'état final.
fn background(work: fn(bool) -> &'static str, delay: Duration, asked: bool) {
    if status() == "ready" || BUSY.swap(true, Relaxed) {
        return changed();
    }
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let end = std::panic::catch_unwind(|| work(asked)).unwrap_or("error");
        BUSY.store(false, Relaxed);
        set(end);
    });
}

/// Cherche une version, sans la télécharger. `asked` : demandé par la personne.
pub fn check(delay: Duration, asked: bool) {
    background(look, delay, asked);
}

/// Installe la version affichée. Appelé seulement après un accord explicite.
pub fn install() {
    if offer().is_some() {
        background(|_| fetch(), Duration::ZERO, true);
    }
}

fn look(_asked: bool) -> &'static str {
    set("checking");
    let found = match search() {
        Ok(found) => found,
        Err(e) => {
            crate::log::line(&format!("mise à jour : {e}"));
            return "error";
        }
    };
    let Some(mut new) = found else {
        return if url().is_empty() { "unset" } else { "current" };
    };
    // Canal stable : une version alpha n'est pas proposée.
    if !alpha_channel() && new.version.contains('-') {
        if let Ok(mut offer) = OFFER.lock() {
            *offer = None;
        }
        return if url().is_empty() { "unset" } else { "current" };
    }
    new.notes = fetch_notes(&new.page).unwrap_or_default();
    let skipped = data("skip-update").and_then(|f| fs::read_to_string(f).ok());
    if let Ok(mut offer) = OFFER.lock() {
        *offer = Some(new.clone());
    }
    if skipped.is_some_and(|v| v.trim() == new.version) {
        return "skipped";
    }
    "available"
}

fn fetch() -> &'static str {
    set("installing");
    let result = offer()
        .ok_or_else(|| "aucune version proposée".to_owned())
        .and_then(|new| {
            let file = get(&file_url(&new.page), MAX_SIZE)?;
            // Exactement le fichier dont l'empreinte a été montrée.
            if hex(&Sha256::digest(&file)) != new.hash {
                return Err("fichier différent de celui qui a été signé".into());
            }
            replace(&file)?;
            Ok(new.version)
        });
    match result {
        Ok(version) => {
            crate::log::line(&format!("mise à jour {version} installée"));
            // La nouvelle version a droit à sa chance.
            crate::guard::ready();
            "ready"
        }
        Err(e) => {
            crate::log::line(&format!("mise à jour : {e}"));
            "failed"
        }
    }
}

/// Ne plus proposer cette version au démarrage.
pub fn skip() {
    if let (Some(file), Some(new)) = (data("skip-update"), offer()) {
        let _ = fs::write(file, new.version);
        set("skipped");
    }
}

/// Ouvre la page des changements dans le navigateur.
pub fn open_page() {
    if let Some(new) = offer().filter(|o| o.page.starts_with("https://")) {
        let _ = Command::new("/usr/bin/open")
            .arg(&new.page)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Commande de la page : `status`, `check`, `page`, `install`, `skip`, `auto`, `manual`, `alpha` ou `stable`.
pub fn command(value: &str) {
    match value {
        "check" => check(Duration::ZERO, true),
        "install" => install(),
        "skip" => skip(),
        "page" => open_page(),
        "auto" => set_auto(true),
        "manual" => set_auto(false),
        "alpha" => set_alpha(true),
        "stable" => set_alpha(false),
        _ => changed(),
    }
}

fn search() -> Outcome<Option<Offer>> {
    let url = url();
    if url.is_empty() {
        return Ok(None);
    }
    let manifest = String::from_utf8(get(&format!("{url}/{MANIFEST}"), 4096)?)
        .map_err(|_| "annonce illisible".to_owned())?;
    let offer = verify(&manifest)?;
    Ok((number(&offer.version) > number(VERSION)).then_some(offer))
}

/// Contrôle la signature de l'annonce : version, empreinte et page.
fn verify(manifest: &str) -> Outcome<Offer> {
    let mut lines = manifest.lines().map(str::trim);
    let mut next = || lines.next().ok_or("annonce incomplète");
    let (version, hash, page, signature) = (next()?, next()?, next()?, next()?);
    let key = <[u8; 32]>::try_from(unhex(KEY.trim())).map_err(|_| "clé publique absente")?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| "clé publique invalide")?;
    let signature = Signature::from_slice(&unhex(signature)).map_err(|_| "signature illisible")?;
    key.verify_strict(
        format!("{DOMAIN}\n{version}\n{hash}\n{page}").as_bytes(),
        &signature,
    )
    .map_err(|_| "signature refusée")?;
    Ok(Offer {
        version: version.into(),
        hash: hash.into(),
        page: page.into(),
        notes: String::new(),
    })
}

/// Adresse de l'API GitHub du corps de la version, quand la page est une version GitHub.
fn notes_url(page: &str) -> Option<String> {
    let (repo, tag) = page.split_once("/releases/tag/")?;
    let repo = repo.strip_prefix("https://github.com/")?.trim_end_matches('/');
    let (owner, name) = repo.split_once('/')?;
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let tag = tag.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    (ok(owner) && ok(name) && ok(tag))
        .then(|| format!("https://api.github.com/repos/{repo}/releases/tags/{tag}"))
}

/// Notes de version : le corps de la release GitHub, facultatif.
/// Un échec réseau ne gêne pas la mise à jour.
fn fetch_notes(page: &str) -> Option<String> {
    let url = notes_url(page)?;
    let data = get_with(&url, 256 << 10, &["Accept: application/vnd.github+json"]).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&data).ok()?;
    let body = json.get("body")?.as_str()?;
    Some(clean_notes(body))
}

/// Un seul champ pour la page : pas de `|` ni de `\r`, taille bornée.
fn clean_notes(text: &str) -> String {
    let flat = text.replace('\r', "").replace('|', "¦");
    let mut out: String = flat.chars().take(1200).collect();
    if flat.chars().count() > 1200 {
        out.push('…');
    }
    out.trim().to_owned()
}

/// Ordre des versions : `0.3.0-alpha.1`, puis `0.3.0-alpha.2`, puis `0.3.0`.
fn number(version: &str) -> [u32; 4] {
    let (main, pre) = match version.split_once('-') {
        Some((main, pre)) => (main, pre.rsplit('.').next().and_then(|n| n.parse().ok())),
        None => (version, Some(u32::MAX)),
    };
    let mut parts = main.split('.').map(|p| p.parse().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    [next(), next(), next(), pre.unwrap_or(0)]
}

/// Avec GitHub, le fichier est joint à la version dont la page est signée.
/// Sinon, il est à côté de l'annonce.
fn file_url(page: &str) -> String {
    match page.split_once("/releases/tag/") {
        Some((repo, tag)) if repo.starts_with("https://github.com/") => {
            format!("{repo}/releases/download/{tag}/{FILE}")
        }
        _ => format!("{}/{FILE}", url()),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .filter_map(|i| u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok())
        .collect()
}

#[repr(C)]
struct DlInfo {
    dli_fname: *const c_char,
    dli_fbase: *mut c_void,
    dli_sname: *const c_char,
    dli_saddr: *mut c_void,
}

extern "C" {
    fn dladdr(address: *const c_void, info: *mut DlInfo) -> c_int;
}

/// Chemin du fichier `fsplus.dylib` chargé.
fn dylib_path() -> Option<PathBuf> {
    let mut info: DlInfo = unsafe { std::mem::zeroed() };
    let found = unsafe { dladdr(dylib_path as *const c_void, &mut info) };
    if found == 0 || info.dli_fname.is_null() {
        return None;
    }
    let text = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) }
        .to_str()
        .ok()?;
    let path = PathBuf::from(text);
    path.is_file().then_some(path)
}

/// Le fichier en cours d'utilisation peut être renommé : la nouvelle version prend sa place.
fn replace(bytes: &[u8]) -> Outcome<()> {
    let file = dylib_path().ok_or("addon introuvable")?;
    let (new, old) = (
        file.with_extension("dylib.new"),
        file.with_extension("dylib.old"),
    );
    let text = |e: std::io::Error| format!("écriture impossible ({e})");
    fs::write(&new, bytes).map_err(text)?;
    let _ = fs::remove_file(&old);
    fs::rename(&file, &old).map_err(text)?;
    fs::rename(&new, &file).map_err(|e| {
        let _ = fs::rename(&old, &file);
        text(e)
    })
}

fn get(url: &str, limit: usize) -> Outcome<Vec<u8>> {
    get_with(url, limit, &[])
}

/// Téléchargement par `curl` : certificats et proxy du système, comme un navigateur.
fn get_with(url: &str, limit: usize, headers: &[&str]) -> Outcome<Vec<u8>> {
    if !url.starts_with("https://") {
        return Err("adresse refusée".into());
    }
    let mut command = Command::new("/usr/bin/curl");
    command.args(["-fsSL", "--max-time", "30", "-A", "FS-Plus"]);
    for header in headers {
        command.arg("-H").arg(header);
    }
    command.arg(url);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    let output = command.output().map_err(|e| format!("réseau ({e})"))?;
    if !output.status.success() {
        return Err(format!(
            "réseau (curl {})",
            output.status.code().unwrap_or(-1)
        ));
    }
    if output.stdout.len() > limit {
        return Err("fichier trop gros".into());
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_in_order() {
        let order = [
            "0.2.0",
            "0.3.0-alpha.1",
            "0.3.0-alpha.2",
            "0.3.0-alpha.10",
            "0.3.0",
            "0.3.1-alpha.1",
        ];
        assert!(order.windows(2).all(|v| number(v[0]) < number(v[1])));
    }

    #[test]
    fn file_beside_its_page() {
        assert_eq!(
            file_url("https://github.com/a/b/releases/tag/v1"),
            "https://github.com/a/b/releases/download/v1/fsplus.dylib"
        );
        assert!(!file_url("https://example.org/releases/tag/v1").contains("example.org"));
    }

    #[test]
    fn github_release_notes_address() {
        assert_eq!(
            notes_url("https://github.com/extraopaa/fs-plus/releases/tag/v0.3.0-alpha.6").as_deref(),
            Some("https://api.github.com/repos/extraopaa/fs-plus/releases/tags/v0.3.0-alpha.6")
        );
        assert_eq!(notes_url("https://example.org/releases/tag/v1"), None);
        assert_eq!(
            notes_url("https://github.com/a/b/releases/tag/v1\nUser-Agent: x"),
            None
        );
    }

    #[test]
    fn notes_are_one_field() {
        assert_eq!(clean_notes("a | b\r\nc  "), "a ¦ b\nc");
        assert!(!clean_notes("x|y").contains('|'));
        assert!(clean_notes(&"x".repeat(1500)).chars().count() <= 1201);
    }

    #[test]
    fn rejects_bad_manifest() {
        assert!(verify("0.3.0\nabc\nhttps://example.org\n00").is_err());
        assert!(verify("").is_err());
    }
}
