//! Section « FS Plus » des réglages, et proposition des mises à jour de l'addon.
//! Rien n'est téléchargé ni installé sans un clic sur « Installer ».

use crate::{chrome::listen, control, desktop, settings};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, Event};

pub const ID: &str = "fs-plus";
const CARD: &str = "fs-card";

#[derive(Clone, Default)]
struct State {
    auto: bool,
    version: String,
    status: String,
    new: String,
    hash: String,
    /// Les versions alpha sont aussi proposées.
    alpha: bool,
    /// Nouveautés de la version proposée, sans caractère `|`.
    notes: String,
}

impl State {
    fn read(text: &str) -> Self {
        let mut parts = text.split('|');
        let mut next = || parts.next().unwrap_or_default().to_owned();
        Self {
            auto: next() == "1",
            version: next(),
            status: next(),
            new: next(),
            hash: next(),
            alpha: next() == "1",
            notes: next(),
        }
    }

    /// Une version attend une réponse.
    fn offered(&self) -> bool {
        ["available", "skipped", "failed"].contains(&self.status.as_str())
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
    /// Raccourci global actif pour montrer ou cacher l'application.
    static HOTKEY: Cell<bool> = const { Cell::new(false) };
}

fn html(french: bool) -> String {
    let t = |fr: &'static str, en: &'static str| if french { fr } else { en };
    let alpha = t(
        "Recevoir aussi les versions alpha",
        "Also receive alpha versions",
    );
    let hotkey = if settings::mac() {
        t(
            "Raccourci global Ctrl+Option+F pour montrer ou cacher l'application",
            "Global shortcut Ctrl+Option+F to show or hide the app",
        )
    } else {
        t(
            "Raccourci global Ctrl+Alt+F pour montrer ou cacher l'application",
            "Global shortcut Ctrl+Alt+F to show or hide the app",
        )
    };
    format!(
        "<div class=\"lg-head\"><div>\
         <p class=\"text-muted-foreground text-xs font-semibold tracking-wide uppercase\">FS Plus</p>\
  <p class=\"text-muted-foreground mt-2 text-sm\">{intro}</p></div>\
  <button type=\"button\" role=\"switch\" class=\"lg-switch\" id=\"fs-auto\" aria-label=\"{auto}\"></button></div>\
  <div class=\"fs-line\"><span id=\"fs-status\" role=\"status\"></span>\
         <button type=\"button\" class=\"lg-button\" data-fs=\"check\">{check}</button></div>\
         <div id=\"fs-offer\"></div>\
  <div class=\"fs-line\"><span>{alpha}<br><small class=\"text-muted-foreground\">{alpha_hint}</small></span>\
  <button type=\"button\" role=\"switch\" class=\"lg-switch\" id=\"fs-alpha\" aria-label=\"{alpha}\"></button></div>\
  <div class=\"fs-line\"><span>{hotkey}</span>\
  <button type=\"button\" role=\"switch\" class=\"lg-switch\" id=\"fs-hotkey\" aria-label=\"{hotkey}\"></button></div>\
  <div class=\"fs-line\"><span id=\"fs-diag\" class=\"text-muted-foreground text-xs\"></span>\
         <button type=\"button\" class=\"lg-button\" data-fs=\"reload\">{reload}</button></div>\
  <p class=\"text-muted-foreground mt-2 text-xs\">{reload_hint}</p>",
        intro = t(
            "Chercher les mises à jour de l'addon au démarrage. Rien n'est installé sans ton accord.",
            "Look for addon updates at startup. Nothing is installed without your consent."
        ),
        auto = t("Chercher les mises à jour au démarrage", "Look for updates at startup"),
        check = t("Vérifier maintenant", "Check now"),
        alpha = alpha,
        alpha_hint = t(
            "Sinon, seules les versions finales sont proposées.",
            "Otherwise, only final versions are offered."
        ),
        hotkey = hotkey,
        reload = t("Recharger l'interface", "Reload the interface"),
        reload_hint = t(
            "Si l'interface se comporte mal après une mise à jour de FranceStudent IA, recharge-la.",
            "If the interface misbehaves after a FranceStudent IA update, reload it."
        ),
    )
}

/// Bloc repliable des nouveautés de la version proposée.
fn notes_html(state: &State, french: bool) -> String {
    if state.notes.is_empty() {
        return String::new();
    }
    let title = if french {
        "Nouveautés de cette version"
    } else {
        "What's new in this version"
    };
    format!(
        "<details class=\"fs-hash\"><summary>{title}</summary>\
         <div data-fs-notes style=\"white-space:pre-wrap\"></div></details>"
    )
}

/// Remplit le bloc des nouveautés par son texte, jamais par du HTML.
fn fill_notes(root: &Element, state: &State) {
    if let Ok(Some(node)) = root.query_selector("[data-fs-notes]") {
        node.set_text_content(Some(&state.notes));
    }
}

/// Ce qu'il faut pour décider : le lien, l'empreinte et les choix.
fn choices(state: &State, french: bool, later: bool) -> String {
    let t = |fr: &'static str, en: &'static str| if french { fr } else { en };
    let hash: String = state.hash.chars().filter(char::is_ascii_hexdigit).collect();
    let button = |action: &str, class: &str, text: &str| {
        format!("<button type=\"button\" class=\"{class}\" data-fs=\"{action}\">{text}</button>")
    };
    let mut html = button(
        "page",
        "fs-link",
        t(
            "Voir les changements et le code",
            "See the changes and the code",
        ),
    );
    html += &format!(
        "<details class=\"fs-hash\"><summary>{}</summary><code>{hash}</code></details>",
        t("Empreinte SHA-256 du fichier", "File SHA-256 hash")
    );
    html += &notes_html(state, french);
    html += "<div class=\"fs-actions\">";
    html += &button("install", "lg-button fs-main", t("Installer", "Install"));
    if later {
        html += &button("later", "lg-button", t("Plus tard", "Later"));
    }
    if state.status != "skipped" {
        html += &button(
            "skip",
            "lg-button",
            t("Ignorer cette version", "Skip this version"),
        );
    }
    html + "</div>"
}

fn sentence(state: &State, french: bool) -> String {
    let new = &state.new;
    let detail = match (state.status.as_str(), french) {
        ("checking", true) => "recherche en cours…".into(),
        ("checking", false) => "checking…".into(),
        ("current", true) => "à jour".into(),
        ("current", false) => "up to date".into(),
        ("error", true) => "vérification impossible pour le moment".into(),
        ("error", false) => "could not check right now".into(),
        ("unset", true) => "mises à jour pas encore disponibles".into(),
        ("unset", false) => "updates not available yet".into(),
        ("available", true) => format!("la version {new} est disponible"),
        ("available", false) => format!("version {new} is available"),
        ("skipped", true) => format!("la version {new} est ignorée"),
        ("skipped", false) => format!("version {new} is skipped"),
        ("installing", true) => format!("installation de la version {new}…"),
        ("installing", false) => format!("installing version {new}…"),
        ("failed", true) => format!("la version {new} n'a pas pu être installée, rien n'a changé"),
        ("failed", false) => format!("version {new} could not be installed, nothing changed"),
        ("ready", true) => format!("la version {new} sera active au prochain démarrage de l'app"),
        ("ready", false) => format!("version {new} will be active the next time the app starts"),
        _ => return format!("Version {}", state.version),
    };
    format!("Version {} : {detail}", state.version)
}

/// Ligne de diagnostic : version de l'addon, verre, contrôle du PC, dernière erreur.
fn diag(doc: &Document) -> String {
    let state = STATE.with(|s| s.borrow().clone());
    let french = settings::french(doc);
    let glass = doc
        .document_element()
        .is_some_and(|h| h.has_attribute("data-lg-on"));
    let control = control::summary(french);
    let last = desktop::last_report();
    let last = if last.is_empty() {
        if french { "aucune".to_owned() } else { "none".to_owned() }
    } else {
        last
    };
    if french {
        format!(
            "FS Plus {} · Liquid Glass : {} · Contrôle du PC : {} · Dernière erreur : {}",
            state.version,
            if glass { "actif" } else { "désactivé" },
            control,
            last
        )
    } else {
        format!(
            "FS Plus {} · Liquid Glass: {} · PC control: {} · Last error: {}",
            state.version,
            if glass { "on" } else { "off" },
            control,
            last
        )
    }
}

pub fn refresh_diag(doc: &Document) {
    if let Some(line) = doc.get_element_by_id("fs-diag") {
        line.set_text_content(Some(&diag(doc)));
    }
}

fn refresh_hotkey(doc: &Document) {
    if let Some(switch) = doc.get_element_by_id("fs-hotkey") {
        let on = HOTKEY.with(|h| h.get());
        let _ = switch.set_attribute("aria-checked", if on { "true" } else { "false" });
    }
}

/// Ajoute la section sous celle du verre, ou la retire avec elle.
pub fn mount(doc: &Document) -> Result<(), JsValue> {
    let (above, current) = (
        doc.get_element_by_id(settings::ID),
        doc.get_element_by_id(ID),
    );
    match (above, current) {
        (Some(above), Some(current)) if above.parent_node() == current.parent_node() => {}
        (Some(above), current) => {
            if let Some(current) = current {
                current.remove();
            }
            let section = doc.create_element("section")?;
            section.set_id(ID);
            section.set_class_name("border-border border-b pb-4 sm:pb-5");
            section.set_inner_html(&html(settings::french(doc)));
            if let Some(parent) = above.parent_node() {
                parent.insert_before(&section, above.next_sibling().as_ref())?;
            }
            close_card(doc);
            show(doc)?;
        }
        (None, Some(current)) => current.remove(),
        (None, None) => {}
    }
    Ok(())
}

fn show(doc: &Document) -> Result<(), JsValue> {
    let state = STATE.with(|s| s.borrow().clone());
    let french = settings::french(doc);
    if let Some(switch) = doc.get_element_by_id("fs-auto") {
        switch.set_attribute("aria-checked", if state.auto { "true" } else { "false" })?;
    }
    if let Some(switch) = doc.get_element_by_id("fs-alpha") {
        switch.set_attribute("aria-checked", if state.alpha { "true" } else { "false" })?;
    }
    refresh_hotkey(doc);
    if let Some(line) = doc.get_element_by_id("fs-status") {
        line.set_text_content(Some(&sentence(&state, french)));
    }
    if let Some(offer) = doc.get_element_by_id("fs-offer") {
        let html = if state.offered() {
            choices(&state, french, false)
        } else {
            String::new()
        };
        offer.set_inner_html(&html);
        fill_notes(&offer, &state);
    }
    if let Some(check) = doc.query_selector("[data-fs=check]")? {
        let busy = ["checking", "installing", "ready"].contains(&state.status.as_str());
        check.toggle_attribute_with_force("disabled", busy)?;
    }
    refresh_diag(doc);
    Ok(())
}

fn close_card(doc: &Document) {
    if let Some(card) = doc.get_element_by_id(CARD) {
        card.remove();
    }
}

/// Carte en bas de la fenêtre. Elle attend une réponse, sans bloquer l'application.
fn card(doc: &Document, state: &State) -> Result<(), JsValue> {
    let open = doc.get_element_by_id(CARD);
    let wanted = match state.status.as_str() {
        "available" => true,
        // La suite n'est affichée que si la réponse a été donnée dans la carte.
        "installing" | "ready" | "failed" => open.is_some(),
        _ => false,
    };
    close_card(doc);
    // Les mêmes choix sont déjà à l'écran quand la section des réglages est ouverte.
    if !wanted || doc.get_element_by_id(ID).is_some() {
        return Ok(());
    }
    let french = settings::french(doc);
    let card = doc.create_element("div")?;
    card.set_id(CARD);
    card.set_attribute("role", "status")?;
    card.set_inner_html("<b>FS Plus</b><p></p>");
    if let Some(text) = card.query_selector("p")? {
        text.set_text_content(Some(&sentence(state, french)));
    }
    let rest = if state.offered() {
        choices(state, french, true)
    } else if state.status == "ready" {
        "<div class=\"fs-actions\"><button type=\"button\" class=\"lg-button\" data-fs=\"later\">OK</button></div>".into()
    } else {
        String::new()
    };
    card.insert_adjacent_html("beforeend", &rest)?;
    fill_notes(&card, state);
    doc.body().ok_or("body")?.append_child(&card)?;
    Ok(())
}

pub fn start(doc: &Document) -> Result<(), JsValue> {
    let page = doc.clone();
    desktop::on_update(move |text| {
        let state = State::read(text);
        let before = STATE.with(|s| s.replace(state.clone()));
        let mut done = show(&page);
        if before.status != state.status {
            done = done.and_then(|_| card(&page, &state));
        }
        if let Err(e) = done {
            desktop::report(&format!("mise à jour non affichée : {e:?}"));
        }
    });
    let page = doc.clone();
    desktop::on_hotkey(move |value| {
        HOTKEY.with(|h| h.set(value == "1"));
        refresh_hotkey(&page);
    });
    let page = doc.clone();
    listen(doc, "click", move |e: Event| {
        // Un vrai clic seulement : aucun script de la page ne peut accepter à la place de la personne.
        if !e.is_trusted() {
            return;
        }
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        if target.id() == "fs-auto" {
            let on = target.get_attribute("aria-checked").as_deref() == Some("true");
            return desktop::update(if on { "manual" } else { "auto" });
        }
        if target.id() == "fs-alpha" {
            let on = target.get_attribute("aria-checked").as_deref() == Some("true");
            return desktop::update(if on { "stable" } else { "alpha" });
        }
        if target.id() == "fs-hotkey" {
            let on = target.get_attribute("aria-checked").as_deref() == Some("true");
            return desktop::hotkey(if on { "off" } else { "on" });
        }
        match target.get_attribute("data-fs").as_deref() {
            Some("later") => close_card(&page),
            Some("reload") => {
                let _ = js_sys::eval("window.location.reload()");
            }
            Some(action @ ("check" | "page" | "install" | "skip")) => {
                desktop::update(action)
            }
            _ => {}
        }
    })?;
    desktop::update("status");
    desktop::hotkey("status");
    Ok(())
}
