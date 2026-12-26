//! Onglet « Contrôle du PC » des réglages : son entrée dans la navigation et sa page.

use crate::{chrome::listen, desktop, settings};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, Event, HtmlElement};

const ID: &str = "fs-control";
/// Entrée ajoutée dans la navigation des réglages.
const TAB: &str = "control";
/// Page du contrôle, insérée dans la zone de contenu des réglages.
const PAGE: &str = "fs-control-page";
/// Icône de pointeur (souris).
const ICON: &str = "m4 4 7.07 17 2.51-7.39L21 11.07z";

thread_local! {
    static STATUS: RefCell<String> = RefCell::new("off".into());
    /// Demander l'accord avant chaque clic ou frappe.
    static CONFIRM: Cell<bool> = const { Cell::new(false) };
    /// Vitesse des gestes : 0 lente, 1 normale, 2 rapide.
    static SPEED: Cell<u8> = const { Cell::new(1) };
    /// L'onglet Contrôle du PC est choisi.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

fn html(french: bool) -> String {
    let t = |fr: &'static str, en: &'static str| if french { fr } else { en };
    let confirm = t(
        "Demander avant chaque clic et chaque frappe",
        "Ask before every click and keystroke",
    );
    let speeds: String = [
        ("slow", t("Lente", "Slow")),
        ("normal", t("Normale", "Normal")),
        ("fast", t("Rapide", "Fast")),
    ]
    .iter()
    .map(|(id, label)| {
    format!("<button type=\"button\" data-fs-speed=\"{id}\">{label}</button>")
    })
    .collect();
    // La vitesse des gestes n'existe que sous Windows.
    let speed_row = if settings::mac() { String::new() } else { format!(
        "<div class=\"fs-line\"><span>{}</span><span role=\"group\">{speeds}</span></div>",
            t("Vitesse des gestes", "Gesture speed")
    ) };
    let mac = settings::mac();
    let intro = if mac {
        t(
            "L'IA voit l'écran et utilise la souris et le clavier quand tu le demandes, avec les modèles Claude et GPT. Il faut aussi, dans Paramètres > Ordinateur : activer les outils, choisir un dossier et ne pas désactiver les commandes. Chaque commande compte comme un message dans ta limite du jour. Une courte consigne est ajoutée à ton premier message. Échap deux fois de suite arrête tout. Sur Mac, autorise aussi FS Plus dans Réglages Système > Confidentialité et sécurité, dans Accessibilité et Enregistrement de l'écran.",
            "The AI sees the screen and uses the mouse and keyboard when you ask, with Claude and GPT models. In Settings > Computer, you also need to turn on the tools, choose a folder and keep commands enabled. Each command counts as a message in your daily limit. A short note is added to your first message. Press Esc twice to stop everything. On Mac, also allow FS Plus in System Settings > Privacy & Security, under Accessibility and Screen Recording.",
        )
    } else {
        t(
            "L'IA voit l'écran et utilise la souris et le clavier quand tu le demandes, avec les modèles Claude et GPT. Il faut aussi, dans Paramètres > Ordinateur : activer les outils, choisir un dossier et ne pas désactiver les commandes. Chaque commande compte comme un message dans ta limite du jour. Une courte consigne est ajoutée à ton premier message. Échap deux fois de suite arrête tout.",
            "The AI sees the screen and uses the mouse and keyboard when you ask, with Claude and GPT models. In Settings > Computer, you also need to turn on the tools, choose a folder and keep commands enabled. Each command counts as a message in your daily limit. A short note is added to your first message. Press Esc twice to stop everything.",
        )
    };
    let confirm_hint = if mac {
        t(
            "L'IA demande ton accord dans une fenêtre avant chaque clic, frappe ou commande.",
            "The AI asks for your consent in a window before every click, keystroke or command.",
        )
    } else {
        t(
            "L'IA demande ton accord dans une fenêtre Windows avant chaque clic, frappe ou commande.",
            "The AI asks for your consent in a Windows dialog before every click, keystroke or command.",
        )
    };
    format!(
 "<div class=\"lg-head\"><div>\
         <p class=\"text-muted-foreground text-xs font-semibold tracking-wide uppercase\">{0}</p>\
         <p class=\"text-muted-foreground mt-2 text-sm\">{1}</p></div>\
  <button type=\"button\" role=\"switch\" class=\"lg-switch\" id=\"fs-control-on\" aria-label=\"{0}\"></button></div>\
  <div class=\"fs-line\"><span id=\"fs-control-status\" role=\"status\"></span></div>\
  <div class=\"fs-line\"><span>{2}<br><small class=\"text-muted-foreground\">{3}</small></span>\
  <button type=\"button\" role=\"switch\" class=\"lg-switch\" id=\"fs-control-confirm\" aria-label=\"{2}\"></button></div>{4}",
        t("Contrôle du PC", "PC control"),
        intro,
        confirm,
        confirm_hint,
        speed_row,
    )
}

fn sentence(french: bool) -> &'static str {
    let (fr, en) = STATUS.with(|s| match s.borrow().as_str() {
        "asking" => ("En attente de ton accord", "Waiting for your consent"),
        "ready" => (
            "Prêt : demande à l'IA de faire quelque chose sur ton PC",
            "Ready: ask the AI to do something on your PC",
        ),
        "stopped" => ("Arrêté avec la touche Échap", "Stopped with the Esc key"),
        _ => ("Désactivé", "Off"),
    });
    if french {
        fr
    } else {
        en
    }
}

/// Résumé court de l'état, pour le diagnostic de la section FS Plus.
pub fn summary(french: bool) -> String {
    let (fr, en) = STATUS.with(|s| match s.borrow().as_str() {
        "asking" => ("en attente d'accord", "waiting for consent"),
        "ready" => ("prêt", "ready"),
        "stopped" => ("arrêté", "stopped"),
        _ => ("désactivé", "off"),
    });
    if french {
        fr.into()
    } else {
        en.into()
    }
}

fn tab_class(mobile: bool, active: bool) -> String {
    let base = if mobile {
        "flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm transition-colors "
    } else {
        "flex shrink-0 items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-sm transition-colors md:w-full "
    };
    let state = if active {
        "bg-accent text-accent-foreground font-medium"
    } else {
        "text-muted-foreground hover:bg-accent/60 hover:text-foreground"
    };
    format!("{base}{state}")
}

const ACTIVE_TOKENS: [&str; 3] = ["bg-accent", "text-accent-foreground", "font-medium"];

fn is_active_class(class: &str) -> bool {
    class.split_whitespace().any(|c| ACTIVE_TOKENS.contains(&c))
}

/// Même classe sans la mise en valeur de l'onglet choisi.
fn dimmed(class: &str) -> String {
    let mut out: Vec<&str> = class
        .split_whitespace()
        .filter(|c| !ACTIVE_TOKENS.contains(c))
        .collect();
    if !out.contains(&"text-muted-foreground") {
        out.extend(["text-muted-foreground", "hover:bg-accent/60", "hover:text-foreground"]);
    }
    out.join(" ")
}

fn make_tab(doc: &Document, mobile: bool, label: &str) -> Result<Element, JsValue> {
    let button = doc.create_element("button")?;
    button.set_attribute("type", "button")?;
    button.set_attribute("data-fs-tab", TAB)?;
    button.set_class_name(&tab_class(mobile, false));
    let ns = "http://www.w3.org/2000/svg";
    let svg = doc.create_element_ns(Some(ns), "svg")?;
    for (name, value) in [
        ("class", "size-4 shrink-0"),
        ("viewBox", "0 0 24 24"),
        ("fill", "none"),
        ("stroke", "currentColor"),
        ("stroke-width", "2"),
        ("stroke-linecap", "round"),
        ("stroke-linejoin", "round"),
        ("aria-hidden", "true"),
    ] {
        svg.set_attribute(name, value)?;
    }
    let path = doc.create_element_ns(Some(ns), "path")?;
    path.set_attribute("d", ICON)?;
    svg.append_child(&path)?;
    button.append_child(&svg)?;
    let span = doc.create_element("span")?;
    span.set_text_content(Some(label));
    button.append_child(&span)?;
    Ok(button)
}

/// Une entrée « Contrôle du PC » après « Apparence », dans chaque barre de navigation des réglages.
fn ensure_tabs(doc: &Document, label: &str) -> Result<(), JsValue> {
    let navs = doc.query_selector_all("[role=dialog] nav")?;
    for i in 0..navs.length() {
        let Some(nav) = navs.item(i).and_then(|n| n.dyn_into::<Element>().ok()) else {
            continue;
        };
        let buttons = nav.query_selector_all("button")?;
        let mut appearance = None;
        for j in 0..buttons.length() {
            let Some(button) = buttons.item(j).and_then(|b| b.dyn_into::<Element>().ok()) else {
                continue;
            };
            let text = button.text_content().unwrap_or_default();
            if matches!(text.trim(), "Apparence" | "Appearance") {
                appearance = Some(button);
                break;
            }
        }
        let Some(appearance) = appearance else {
            continue;
        };
        let button = match nav.query_selector(&format!("[data-fs-tab={TAB}]"))? {
            Some(button) => button,
            None => {
                let mobile = appearance.class_name().contains("rounded-xl");
                let button = make_tab(doc, mobile, label)?;
                if let Some(parent) = appearance.parent_node() {
                    parent.insert_before(&button, appearance.next_sibling().as_ref())?;
                }
                button
            }
        };
        if let Some(span) = button.query_selector("span")? {
            if span.text_content().as_deref() != Some(label) {
                span.set_text_content(Some(label));
            }
        }
        let mobile = button.class_name().contains("rounded-xl");
        let class = tab_class(mobile, ACTIVE.get());
        if button.class_name() != class {
            button.set_class_name(&class);
        }
        // Un seul onglet en valeur : ceux de l'application sont éteints pendant que le nôtre est choisi.
        for j in 0..buttons.length() {
            let Some(other) = buttons.item(j).and_then(|b| b.dyn_into::<Element>().ok()) else {
                continue;
            };
            if other.get_attribute("data-fs-tab").is_some() {
                continue;
            }
            if ACTIVE.get() {
                let current = other.class_name();
                if is_active_class(&current) {
                    let _ = other.set_attribute("data-fs-tab-class", &current);
                    other.set_class_name(&dimmed(&current));
                }
            } else if let Some(original) = other.get_attribute("data-fs-tab-class") {
                // L'application a pu réécrire la classe entre-temps : on ne restaure que la nôtre.
                if other.class_name() == dimmed(&original) {
                    other.set_class_name(&original);
                }
                let _ = other.remove_attribute("data-fs-tab-class");
            }
        }
    }
    Ok(())
}

/// Titre en haut de la page des réglages : celui de l'application est masqué pendant que
/// l'onglet est choisi, et un titre « Contrôle du PC » prend sa place.
fn title(scroll: &Element, ours: bool, label: &str) -> Result<(), JsValue> {
    let Some(header) = scroll.first_element_child() else {
        return Ok(());
    };
    // `.tracking-tight` est aussi la classe de notre propre titre : on ignore le nôtre.
    let Some(real) = header.query_selector(".tracking-tight:not([data-fs-tab-title])")? else {
        return Ok(());
    };
    let own = header.query_selector(&format!("[data-fs-tab-title={TAB}]"))?;
    if !ours {
        if let Some(own) = own {
            own.remove();
            if let Ok(html) = real.dyn_into::<HtmlElement>() {
                let _ = html.style().remove_property("display");
            }
        }
        return Ok(());
    }
    if let Ok(html) = real.clone().dyn_into::<HtmlElement>() {
        if html.style().get_property_value("display").ok().as_deref() != Some("none") {
            let _ = html.style().set_property("display", "none");
        }
    }
    let own = match own {
        Some(own) => own,
        None => {
            let own = real
                .owner_document()
                .ok_or_else(|| JsValue::from_str("document"))?
                .create_element("div")?;
            own.set_class_name(&real.class_name());
            own.set_attribute("data-fs-tab-title", TAB)?;
            if let Some(parent) = real.parent_node() {
                parent.insert_before(&own, Some(&real))?;
            }
            own
        }
    };
    if own.text_content().as_deref() != Some(label) {
        own.set_text_content(Some(label));
    }
    Ok(())
}

/// Ajoute l'onglet dans la navigation des réglages et, s'il est choisi, sa page à la place
/// du contenu de la section affichée. Appelé à chaque balayage de la page.
pub fn mount(doc: &Document) -> Result<(), JsValue> {
    let Some(scroll) = doc.query_selector("[role=dialog] [data-settings-scroll]")? else {
        ACTIVE.set(false);
        return Ok(());
    };
    let french = settings::french(doc);
    let label = if french { "Contrôle du PC" } else { "PC control" };
    ensure_tabs(doc, label)?;
    if ACTIVE.get() {
        let lang = if french { "1" } else { "0" };
        if let Some(old) = scroll.query_selector(&format!("#{PAGE}"))? {
            if old.get_attribute("data-fs-fr").as_deref() != Some(lang) {
                old.remove();
            }
        }
        if scroll.query_selector(&format!("#{PAGE}"))?.is_none() {
            let page = doc.create_element("div")?;
            page.set_id(PAGE);
            page.set_attribute("data-fs-fr", lang)?;
            page.set_class_name("space-y-4 pb-4 sm:space-y-5 sm:pb-0");
            page.set_inner_html(&format!(
                "<section id=\"{ID}\" class=\"border-border border-b pb-4 sm:pb-5\">{}</section>",
                html(french)
            ));
            scroll.append_child(&page)?;
        }
        // Le contenu de la section affichée par l'application reste monté mais caché.
        let children = scroll.children();
        for i in 1..children.length() {
            if let Some(child) = children.item(i) {
                if child.id() != PAGE && !child.has_attribute("data-fs-hidden") {
                    let _ = child.set_attribute("data-fs-hidden", "");
                }
            }
        }
        title(&scroll, true, label)?;
        show(doc);
    } else {
        if let Some(page) = scroll.query_selector(&format!("#{PAGE}"))? {
            page.remove();
        }
        let marked = scroll.query_selector_all("[data-fs-hidden]")?;
        for i in 0..marked.length() {
            if let Some(el) = marked.item(i).and_then(|e| e.dyn_into::<Element>().ok()) {
                let _ = el.remove_attribute("data-fs-hidden");
            }
        }
        title(&scroll, false, label)?;
    }
    Ok(())
}

fn on() -> bool {
    STATUS.with(|s| ["asking", "ready"].contains(&s.borrow().as_str()))
}

fn confirm_on() -> bool {
    CONFIRM.with(|c| c.get())
}

/// Bandeau d'arrêt dans la page, sur macOS seulement : le bandeau natif n'existe que
/// sous Windows. Affiché quand le contrôle est prêt.
fn banner(doc: &Document) {
    let show = settings::mac() && STATUS.with(|s| s.borrow().as_str() == "ready");
    let Some(body) = doc.body() else {
        return;
    };
    let existing = doc.get_element_by_id("fs-control-banner");
    if !show {
        if let Some(el) = existing {
            let _ = el.remove_attribute("data-on");
        }
        return;
    }
    let french = settings::french(doc);
    let (text, stop) = if french {
        ("L'IA contrôle ton PC", "Arrêter")
    } else {
        ("The AI is controlling your PC", "Stop")
    };
    let el = match existing {
        Some(el) => el,
        None => {
            let Ok(el) = doc.create_element("div") else {
                return;
            };
            el.set_id("fs-control-banner");
            let _ = el.set_attribute("role", "status");
            let _ = body.append_child(&el);
            el
        }
    };
    match el.query_selector("span").ok().flatten() {
        Some(span) => {
            if span.text_content().as_deref() != Some(text) {
                span.set_text_content(Some(text));
            }
            if let Some(button) = doc.get_element_by_id("fs-control-stop") {
                if button.text_content().as_deref() != Some(stop) {
                    button.set_text_content(Some(stop));
                }
            }
        }
        None => {
            let (Ok(span), Ok(button)) = (doc.create_element("span"), doc.create_element("button"))
            else {
                return;
            };
            span.set_text_content(Some(text));
            button.set_id("fs-control-stop");
            let _ = button.set_attribute("type", "button");
            button.set_text_content(Some(stop));
            let _ = el.append_child(&span);
            let _ = el.append_child(&button);
        }
    }
    if !el.has_attribute("data-on") {
        let _ = el.set_attribute("data-on", "");
    }
}

/// Met à jour les interrupteurs et l'état, sans rien réécrire s'ils sont déjà justes.
fn show(doc: &Document) {
    if let Some(switch) = doc.get_element_by_id("fs-control-on") {
        let want = if on() { "true" } else { "false" };
        if switch.get_attribute("aria-checked").as_deref() != Some(want) {
            let _ = switch.set_attribute("aria-checked", want);
        }
    }
    if let Some(switch) = doc.get_element_by_id("fs-control-confirm") {
        let want = if confirm_on() { "true" } else { "false" };
        if switch.get_attribute("aria-checked").as_deref() != Some(want) {
            let _ = switch.set_attribute("aria-checked", want);
        }
    }
    let buttons = doc.query_selector_all("[data-fs-speed]");
    if let Ok(buttons) = buttons {
        let chosen = ["slow", "normal", "fast"][SPEED.get().min(2) as usize];
        for i in 0..buttons.length() {
            let Some(button) = buttons.item(i).and_then(|b| b.dyn_into::<Element>().ok()) else {
                continue;
        };
            let pressed = button.get_attribute("data-fs-speed").as_deref() == Some(chosen);
            let class = if pressed {
                "rounded-lg px-2.5 py-1.5 text-sm bg-accent text-accent-foreground font-medium"
            } else {
                "rounded-lg px-2.5 py-1.5 text-sm text-muted-foreground"
        };
            if button.class_name() != class {
                button.set_class_name(class);
     let _ = button.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
}
}
    }
    if let Some(line) = doc.get_element_by_id("fs-control-status") {
        let want = sentence(settings::french(doc));
        if line.text_content().as_deref() != Some(want) {
            line.set_text_content(Some(want));
        }
    }
    banner(doc);
}

pub fn start(doc: &Document) -> Result<(), JsValue> {
    let page = doc.clone();
    desktop::on_control(move |value| {
        // `<état>|<confirmation>` : l'ancien format sans `|` reste accepté.
        let mut parts = value.split('|');
        STATUS.with(|s| *s.borrow_mut() = parts.next().unwrap_or_default().to_owned());
        CONFIRM.with(|c| c.set(parts.next() == Some("1")));
        SPEED.set(parts.next().and_then(|s| s.parse().ok()).unwrap_or(1));
        show(&page);
        crate::addon::refresh_diag(&page);
    });
    let page = doc.clone();
    listen(doc, "click", move |e: Event| {
        // Un vrai clic seulement. Le composant demande ensuite l'accord dans une fenêtre de Windows.
        if !e.is_trusted() {
            return;
        }
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        if target
            .closest(&format!("[data-fs-tab={TAB}]"))
            .ok()
            .flatten()
            .is_some()
        {
            if !ACTIVE.get() {
                ACTIVE.set(true);
                if let Err(err) = mount(&page) {
                    desktop::report(&format!("onglet contrôle : {err:?}"));
                }
            }
            return;
        }
        // Un autre onglet des réglages : on rend la main à l'application.
        if ACTIVE.get() && target.closest("nav button").ok().flatten().is_some() {
            ACTIVE.set(false);
            if let Err(err) = mount(&page) {
                desktop::report(&format!("onglet contrôle : {err:?}"));
            }
            return;
        }
        if let Some(speed) = target.get_attribute("data-fs-speed") {
            desktop::control(&speed);
        } else if target.id() == "fs-control-on" {
            desktop::control(if on() { "off" } else { "on" });
        } else if target.id() == "fs-control-confirm" {
            desktop::control(if confirm_on() { "noconfirm" } else { "confirm" });
        } else if target.id() == "fs-control-stop" {
            desktop::control("off");
        }
    })?;
    desktop::control("status");
    Ok(())
}
