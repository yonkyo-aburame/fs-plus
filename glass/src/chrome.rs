//! Boutons de fenêtre Windows et zone de déplacement.

use crate::desktop;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, Event, EventTarget, MouseEvent};

/// Hauteur de la bande de déplacement, et marge laissée au redimensionnement.
const BAR: i32 = 40;
const EDGE: i32 = 6;
const INTERACTIVE: &str = "button,a,input,textarea,select,label,summary,video,audio,iframe,\
    [contenteditable=true],[role=button],[role=menu],[role=menuitem],[role=option],[role=slider],\
    [role=tab],[role=listbox],[tabindex]:not([tabindex='-1'])";

pub fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(
    target: &EventTarget,
    name: &str,
    f: impl FnMut(E) + 'static,
) -> Result<(), JsValue> {
    let cb = Closure::<dyn FnMut(E)>::new(f);
    target.add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())?;
    cb.forget(); // vit aussi longtemps que la page
    Ok(())
}

/// La fenêtre occupe-t-elle tout l'espace de travail de l'écran ?
fn is_maximized() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let number = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let Ok(screen) = window.screen() else {
        return false;
    };
    number(window.inner_width()) >= screen.avail_width().unwrap_or(i32::MAX) as f64 - 2.0
        && number(window.inner_height()) >= screen.avail_height().unwrap_or(i32::MAX) as f64 - 2.0
}

pub fn start(doc: &Document) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("window")?;
    let html = doc.document_element().ok_or("html")?;
    if crate::settings::mac() {
        let _ = html.set_attribute("data-fs-mac", "");
    }

    // Les icônes viennent de la police système de Windows (voir style.css).
    let controls = doc.create_element("div")?;
    controls.set_id("lg-controls");
    for (action, label) in [
        ("pin", "Garder au premier plan"),
        ("minimize", "Réduire"),
        ("zoom", "Agrandir ou restaurer"),
        ("close", "Fermer"),
    ] {
        let button = doc.create_element("button")?;
        button.set_attribute("type", "button")?;
        button.set_attribute("aria-label", label)?;
        button.set_attribute("title", label)?;
        button.set_attribute("data-action", action)?;
        if action == "pin" {
            // Après un rechargement de la page, le bouton et la fenêtre repartent d'accord.
            desktop::action("unpin");
            button.set_attribute("aria-pressed", "false")?;
            let pin = button.clone();
            listen(&button, "click", move |_: Event| {
                let on = pin.get_attribute("aria-pressed").as_deref() != Some("true");
                let _ = pin.set_attribute("aria-pressed", if on { "true" } else { "false" });
                desktop::action(if on { "pin" } else { "unpin" });
            })?;
        } else {
            listen(&button, "click", move |_: Event| desktop::action(action))?;
        }
        controls.append_child(&button)?;
    }
    doc.body().ok_or("body")?.append_child(&controls)?;

    let top = doc.create_element("div")?;
    top.set_id("lg-top");
    listen(&top, "mousedown", |e: MouseEvent| {
        if e.button() == 0 {
            e.prevent_default();
            desktop::action("top");
        }
    })?;
    doc.body().ok_or("body")?.append_child(&top)?;

    listen(doc, "mousedown", |e: MouseEvent| {
        if e.button() != 0 || e.client_y() < EDGE || e.client_y() >= BAR {
            return;
        }
        let target = e.target().and_then(|t| t.dyn_into::<Element>().ok());
        if target.is_none_or(|t| t.closest(INTERACTIVE).ok().flatten().is_some()) {
            return;
        }
        e.prevent_default();
        desktop::action(if e.detail() == 2 { "zoom" } else { "drag" });
    })?;

    let root = html.clone();
    let update = move || {
        let _ = root.toggle_attribute_with_force("data-maximized", is_maximized());
    };
    update();
    listen(&window, "resize", move |_: Event| update())?;

    // Boutons estompés quand la fenêtre n'est pas active.
    for (event, active) in [("focus", true), ("blur", false)] {
        let html = html.clone();
        listen(&window, event, move |_: Event| {
            let _ = html.toggle_attribute_with_force("data-inactive", !active);
        })?;
    }
    Ok(())
}
