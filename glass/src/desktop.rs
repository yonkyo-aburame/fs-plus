//! Échanges avec le composant installé dans l'application, par messages `fsplus:nom:valeur`.

use std::cell::RefCell;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{js_sys, EventTarget};

type Handler = Box<dyn Fn(&str)>;
thread_local! {
    static HANDLERS: RefCell<Vec<(&'static str, Handler)>> = const { RefCell::new(Vec::new()) };
    /// Dernière erreur signalée par la page, pour le diagnostic.
    static LAST_REPORT: RefCell<String> = const { RefCell::new(String::new()) };
}

fn webview() -> Result<JsValue, JsValue> {
    let window = web_sys::window().ok_or("window")?;
    let chrome = js_sys::Reflect::get(&window, &"chrome".into())?;
    js_sys::Reflect::get(&chrome, &"webview".into())
}

fn post(name: &str, value: &str) -> Result<(), JsValue> {
    let webview = webview()?;
    let send: js_sys::Function =
        js_sys::Reflect::get(&webview, &"postMessage".into())?.dyn_into()?;
    send.call1(&webview, &format!("fsplus:{name}:{value}").into())?;
    Ok(())
}

/// Écoute les réponses. À appeler une fois, au démarrage.
pub fn start() -> Result<(), JsValue> {
    let listen = Closure::<dyn FnMut(JsValue)>::new(|event: JsValue| {
        let data = js_sys::Reflect::get(&event, &"data".into())
            .ok()
            .and_then(|d| d.as_string());
        let Some((name, value)) = data
            .as_deref()
            .and_then(|d| d.strip_prefix("fsplus:")?.split_once(':'))
        else {
            return;
        };
        HANDLERS.with(|h| {
            for (wanted, handler) in h.borrow().iter() {
                if *wanted == name {
                    handler(value);
                }
            }
        });
    });
    webview()?
        .unchecked_ref::<EventTarget>()
        .add_event_listener_with_callback("message", listen.as_ref().unchecked_ref())?;
    listen.forget(); // vit aussi longtemps que la page
    Ok(())
}

fn on(name: &'static str, handler: impl Fn(&str) + 'static) {
    HANDLERS.with(|h| h.borrow_mut().push((name, Box::new(handler))));
}

pub fn ready() {
    let _ = post("ready", "");
}

pub fn action(name: &str) {
    let _ = post("action", name);
}

pub fn report(status: &str) {
    LAST_REPORT.with(|r| *r.borrow_mut() = status.chars().take(200).collect());
    let _ = post("report", status);
}

/// Dernière erreur signalée par la page, ou texte vide.
pub fn last_report() -> String {
    LAST_REPORT.with(|r| r.borrow().clone())
}

/// État des mises à jour : `recherche|version|état|nouvelle version|empreinte|alpha|notes`.
pub fn on_update(handler: impl Fn(&str) + 'static) {
    on("update", handler);
}

/// `status`, `check`, `page`, `install`, `skip`, `auto`, `manual`, `alpha` ou `stable`.
pub fn update(command: &str) {
    let _ = post("update", command);
}

/// État du contrôle du PC : `<état>|<confirmation>`.
pub fn on_control(handler: impl Fn(&str) + 'static) {
    on("control", handler);
}

/// `status`, `on`, `off`, `confirm` ou `noconfirm`.
pub fn control(command: &str) {
    let _ = post("control", command);
}

/// Raccourci global : `1` quand il est actif, `0` sinon.
pub fn on_hotkey(handler: impl Fn(&str) + 'static) {
    on("hotkey", handler);
}

/// `status`, `on` ou `off`.
pub fn hotkey(command: &str) {
    let _ = post("hotkey", command);
}

/// Position des plaques, pour le rendu en direct.
pub fn layout(layout: &str) {
    let _ = post("layout", layout);
}

/// Démarre le verre en direct. `ready(false)` : il n'est pas disponible.
pub fn live(ready: impl Fn(bool) + 'static) -> Result<(), JsValue> {
    on("live", move |v| ready(v == "1"));
    post("start", "")
}

/// Une image du verre en direct (`data:`), envoyée par le composant natif.
pub fn on_frame(handler: impl Fn(&str) + 'static) {
    on("frame", handler);
}

/// Demande le fond d'écran, utilisé quand le rendu en direct est impossible.
/// La demande peut partir pendant une réponse : l'abonnement est pris à l'avance.
pub fn on_wallpaper(ready: impl Fn(String) + 'static) {
    on("wallpaper", move |v| ready(v.to_owned()));
}

pub fn wallpaper() -> Result<(), JsValue> {
    post("wallpaper", "")
}
