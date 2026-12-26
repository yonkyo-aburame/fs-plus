//! Branchement sur WKWebView : scripts injectés, réception des messages et envoi vers la page.

use crate::objc::{self, Id, Sel};
use std::collections::VecDeque;
use std::panic::AssertUnwindSafe;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock};

/// Pont `window.chrome.webview` pour la page (même contrat que WebView2).
const SHIM: &str = include_str!("shim.js");
/// Script complet : pont, contrôle du PC, suivi, verre et chargeur.
const PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/page.js"));

static HANDLER: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(ptr::null_mut());
static WEBVIEW: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(ptr::null_mut());
static QUEUE: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static PREPARED: OnceLock<Mutex<Vec<(usize, usize)>>> = OnceLock::new();

static LOAD_REQUEST: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(ptr::null_mut());
static LOAD_FILE: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(ptr::null_mut());
static LOAD_HTML: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(ptr::null_mut());

fn old<F: Copy>(slot: &AtomicPtr<std::ffi::c_void>) -> Option<F> {
    let pointer = slot.load(Ordering::Relaxed);
    if pointer.is_null() {
        return None;
    }
    Some(unsafe { std::mem::transmute_copy(&pointer) })
}

/// Remplace les méthodes de chargement de WKWebView pour poser nos scripts avant la page.
pub unsafe fn install() -> bool {
    let o = objc::objc();
    if !o.ready() {
        crate::log::line("mac: runtime Objective-C introuvable");
        return false;
    }
    let class = o.class("WKWebView");
    if class.is_null() {
        crate::log::line("mac: WKWebView introuvable");
        return false;
    }
    let mut installed = false;
    for (name, ours, slot) in [
        (
            "loadRequest:",
            load_request as *const () as *mut std::ffi::c_void,
            &LOAD_REQUEST,
        ),
        (
            "loadFileURL:allowingReadAccessToURL:",
            load_file as *const () as *mut std::ffi::c_void,
            &LOAD_FILE,
        ),
        (
            "loadHTMLString:baseURL:",
            load_html as *const () as *mut std::ffi::c_void,
            &LOAD_HTML,
        ),
    ] {
        let method = o.method(class, name);
        if method.is_null() {
            continue;
        }
        let previous = o.swap_impl(method, ours);
        if !previous.is_null() {
            slot.store(previous, Ordering::Relaxed);
            installed = true;
        }
    }
    if installed {
        crate::log::line("mac: branchement WKWebView");
    } else {
        crate::log::line("mac: méthodes de chargement introuvables");
    }
    installed
}

unsafe extern "C" fn load_request(this: Id, cmd: Sel, request: Id) {
    let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
        prepare(this);
        if let Some(previous) = old::<unsafe extern "C" fn(Id, Sel, Id)>(&LOAD_REQUEST) {
            previous(this, cmd, request);
        }
    }));
}

unsafe extern "C" fn load_file(this: Id, cmd: Sel, url: Id, access: Id) {
    let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
        prepare(this);
        if let Some(previous) = old::<unsafe extern "C" fn(Id, Sel, Id, Id)>(&LOAD_FILE) {
            previous(this, cmd, url, access);
        }
    }));
}

unsafe extern "C" fn load_html(this: Id, cmd: Sel, html: Id, base: Id) {
    let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
        prepare(this);
        if let Some(previous) = old::<unsafe extern "C" fn(Id, Sel, Id, Id)>(&LOAD_HTML) {
            previous(this, cmd, html, base);
        }
    }));
}

/// Ajoute le gestionnaire de messages et le script à la page, une fois par page.
unsafe fn prepare(webview: Id) {
    if webview.is_null() {
        return;
    }
    let o = objc::objc();
    let config = o.id0(webview, "configuration");
    let controller = o.id0(config, "userContentController");
    if controller.is_null() {
        return;
    }
    let prepared = PREPARED.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut list) = prepared.lock() {
        let key = (webview as usize, controller as usize);
        if list.contains(&key) {
            return;
        }
        list.push(key);
    }
    let handler = ensure_handler();
    if handler.is_null() {
        crate::log::line("mac: gestionnaire de messages indisponible");
        return;
    }
    let name = o.string("fsplus");
    o.void2(controller, "addScriptMessageHandler:name:", handler, name);
    o.release(name);
    let source = o.string(&format!("{SHIM}\n{PAGE}"));
    if source.is_null() {
        crate::log::line("mac: script de la page illisible");
        return;
    }
    let script = o.script(source, true);
    o.release(source);
    if !script.is_null() {
        o.void1(controller, "addUserScript:", script);
        o.release(script);
    }
    WEBVIEW.store(webview, Ordering::Release);
    crate::log::line("mac: page préparée");
    crate::native::resume_hotkey();
    schedule_pump();
}

/// Crée la classe Objective-C qui reçoit les messages de la page (`FsPlusHandler`).
unsafe fn ensure_handler() -> Id {
    let current = HANDLER.load(Ordering::Acquire);
    if !current.is_null() {
        return current;
    }
    let o = objc::objc();
    let mut class = o.class("FsPlusHandler");
    if class.is_null() {
        class = o.allocate_class("FsPlusHandler", "NSObject");
        if class.is_null() {
            return ptr::null_mut();
        }
        let receive = did_receive as *const () as *mut std::ffi::c_void;
        let pump = pump_callback as *const () as *mut std::ffi::c_void;
        if !o.add_method(
            class,
            "userContentController:didReceiveScriptMessage:",
            receive,
            "v@:@",
        ) {
            return ptr::null_mut();
        }
        if !o.add_method(class, "pump:", pump, "v@:@") {
            return ptr::null_mut();
        }
        o.register_class(class);
    }
    let object = o.id0(class, "alloc");
    let object = o.id0(object, "init");
    if object.is_null() {
        return object;
    }
    HANDLER.store(object, Ordering::Release);
    object
}

unsafe extern "C" fn did_receive(_this: Id, _cmd: Sel, _controller: Id, message: Id) {
    let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let o = objc::objc();
        let body = o.id0(message, "body");
        let Some(text) = o.text(body) else {
            return;
        };
        if let Some(rest) = text.strip_prefix("fsplus:") {
            let (name, value) = rest.split_once(':').unwrap_or((rest, ""));
            receive(name, value);
        }
    }));
}

unsafe extern "C" fn pump_callback(_this: Id, _cmd: Sel, _argument: Id) {
    let _ = std::panic::catch_unwind(|| drain());
}

/// WebView active, ou pointeur nul.
pub fn webview() -> Id {
    WEBVIEW.load(Ordering::Acquire)
}

/// Message de la page vers le composant natif.
fn receive(name: &str, value: &str) {
    match name {
        "ready" => {
            crate::guard::ready();
            crate::control::begin();
            crate::log::line("page prête");
        }
        "action" => unsafe { crate::native::action(value) },
        "start" => unsafe { crate::live::start() },
        "layout" => unsafe { crate::live::layout(value) },
        "wallpaper" => {
            std::thread::spawn(|| match crate::native::wallpaper() {
                Some(url) => send("wallpaper", &url),
                None => crate::log::line("fond d'écran introuvable"),
            });
        }
        "update" => crate::update::command(value),
        "hotkey" => unsafe { crate::native::hotkey_command(value) },
        "control" => match value {
            "on" => crate::control::ask(),
            "off" => crate::control::stop("off"),
            "confirm" => crate::control::set_confirm(true),
            "noconfirm" => crate::control::set_confirm(false),
            _ => crate::control::send_state(),
        },
        "pc" => crate::control::run(value),
        "work" => crate::work::run(value),
        "browse" => crate::work::browse(value),
        "report" => crate::log::line(&value.chars().take(400).collect::<String>()),
        _ => {}
    }
}

/// Envoie `fsplus:nom:valeur` à la page. Utilisable depuis n'importe quel fil.
pub fn send(name: &str, value: &str) {
    let message = format!("fsplus:{name}:{value}");
    match QUEUE.lock() {
        Ok(mut queue) => queue.push_back(message),
        Err(_) => return,
    }
    schedule_pump();
}

/// Envoie une image du verre en direct (`data:`). Une seule image en attente : la plus récente.
pub fn send_frame(frame: &str) {
    let message = format!("fsplus:frame:{frame}");
    match QUEUE.lock() {
        Ok(mut queue) => {
            queue.retain(|m| !m.starts_with("fsplus:frame:"));
            queue.push_back(message);
        }
        Err(_) => return,
    }
    schedule_pump();
}

fn schedule_pump() {
    if objc::on_main_thread() {
        drain();
    } else {
        let handler = HANDLER.load(Ordering::Acquire);
        if !handler.is_null() {
            unsafe { objc::objc().perform_on_main(handler, "pump:", ptr::null_mut()) };
        }
    }
}

/// Exécute le JavaScript en attente sur le fil principal.
fn drain() {
    let view = webview();
    if view.is_null() {
        return;
    }
    loop {
        let message = match QUEUE.lock() {
            Ok(mut queue) => queue.pop_front(),
            Err(_) => None,
        };
        let Some(message) = message else {
            break;
        };
        let literal = serde_json::to_string(&message).unwrap_or_else(|_| "\"\"".to_owned());
        let javascript = format!("window.__fsPlusDeliver && window.__fsPlusDeliver({literal})");
        unsafe {
            let o = objc::objc();
            let text = o.string(&javascript);
            if text.is_null() {
                continue;
            }
            o.evaluate(view, text);
            o.release(text);
        }
    }
}
