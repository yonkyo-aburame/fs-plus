//! Réglages du verre : enregistrement, et section ajoutée sous le choix du thème.

use crate::{chrome::listen, Glass};
use std::rc::Rc;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Document, Element, Event, HtmlInputElement, Storage};

const STORE: &str = "fs-liquid-glass";
/// Début d'un code de réglage, avec sa version.
const CODE: &str = "FSG2:";
/// Ancien code : le verre seul, sans le mode automatique ni le thème.
const OLD_CODE: &str = "FSG1:";
/// Thèmes de l'application FranceStudent IA (classes posées sur `<html>`).
const THEMES: [&str; 20] = [
    "light",
    "gris",
    "dark",
    "gradien",
    "graphite",
    "aurora",
    "synthwave",
    "lagoon",
    "ember",
    "matcha",
    "midnight",
    "rose",
    "citrus",
    "ocean",
    "dusk",
    "obsidian",
    "amethyst",
    "spruce",
    "ruby",
    "cobalt",
];
/// Clé où l'application (next-themes) garde le thème choisi.
const THEME_KEY: &str = "theme";
pub const ID: &str = "lg-settings";

pub const REFRACTION: usize = 0;
pub const BLUR: usize = 1;
pub const READING: usize = 2;
pub const ABERRATION: usize = 3;
pub const EDGE: usize = 4;
pub const BEVEL: usize = 5;
pub const RADIUS: usize = 6;
pub const SATURATION: usize = 7;
pub const BRIGHTNESS: usize = 8;
pub const SHADOW: usize = 9;
pub const FPS: usize = 10;
const COUNT: usize = 11;

/// Apparence automatique : non, suivre Windows, ou la nuit (20 h – 8 h).
pub const AUTO_OFF: u8 = 0;
pub const AUTO_SYSTEM: u8 = 1;
pub const AUTO_NIGHT: u8 = 2;

/// Curseurs : nom français, nom anglais, minimum, maximum, pas.
const SLIDERS: [(&str, &str, f64, f64, f64); COUNT] = [
    ("Déformation", "Refraction", 0.0, 2.0, 0.01),
    ("Flou", "Blur", 0.0, 1.0, 0.01),
    ("Confort de lecture", "Reading comfort", 0.0, 1.0, 0.01),
    (
        "Irisation des bords",
        "Chromatic aberration",
        0.0,
        0.3,
        0.005,
    ),
    ("Reflet des bords", "Edge highlight", 0.0, 1.0, 0.01),
    ("Épaisseur du bord", "Bevel depth", 1.0, 100.0, 1.0),
    ("Arrondi", "Corner radius", 0.0, 60.0, 1.0),
    ("Saturation", "Saturation", -1.0, 1.0, 0.01),
    ("Luminosité", "Brightness", -0.5, 0.5, 0.01),
    ("Ombre", "Shadow", 0.0, 1.0, 0.01),
    (
        "Images par seconde du fond",
        "Background frame rate",
        5.0,
        60.0,
        5.0,
    ),
];

/// Types de verre : nom, description française et anglaise, valeurs.
const KINDS: [(&str, &str, &str, [f64; COUNT]); 6] = [
    (
        "Regular",
        "Net, déformé sur les bords",
        "Clear, bent at the edges",
        [0.69, 0.0, 0.6, 0.05, 0.05, 40.0, 26.0, 0.0, 0.0, 0.3, 30.0],
    ),
    (
        "Frosted",
        "Dépoli, le plus lisible",
        "Frosted, easiest to read",
        [0.69, 0.5, 0.6, 0.05, 0.05, 40.0, 26.0, 0.0, 0.0, 0.3, 30.0],
    ),
    (
        "Dome",
        "Bombé, effet loupe",
        "Domed, magnifying",
        [1.2, 0.0, 0.6, 0.05, 0.15, 30.0, 30.0, 0.0, 0.0, 0.2, 30.0],
    ),
    (
        "Clair",
        "Très transparent, à peine voilé",
        "Very clear, barely tinted",
        [0.40, 0.0, 0.55, 0.03, 0.10, 25.0, 22.0, 0.05, 0.02, 0.25, 30.0],
    ),
    (
        "Océan",
        "Léger voile bleu, bords irisés",
        "Light blue tint, iridescent edges",
        [0.80, 0.25, 0.65, 0.14, 0.08, 45.0, 28.0, 0.18, -0.03, 0.35, 30.0],
    ),
    (
        "Discret",
        "Flou doux, déformation légère",
        "Soft blur, light bending",
        [0.35, 0.35, 0.72, 0.02, 0.04, 30.0, 20.0, 0.0, 0.0, 0.18, 30.0],
    ),
];
const DOME: usize = 2;

#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub on: bool,
    pub kind: usize,
    pub values: [f64; COUNT],
    /// Apparence automatique : `AUTO_OFF`, `AUTO_SYSTEM` ou `AUTO_NIGHT`.
    pub auto: u8,
}

impl Look {
    pub fn preset(kind: usize) -> Self {
        let kind = kind.min(KINDS.len() - 1);
        Self {
            on: true,
            kind,
            values: KINDS[kind].3,
            auto: AUTO_OFF,
        }
    }

    /// Verre reposant pour les yeux quand l'état sombre est actif : confort de lecture plus
    /// fort, luminosité et saturation un peu plus basses. Les valeurs choisies ne changent pas.
    pub fn effective(&self, dark: bool) -> Look {
        if self.auto == AUTO_OFF || !dark {
            return *self;
        }
        let mut look = *self;
        look.values[READING] = look.values[READING].max(0.75);
        look.set(BRIGHTNESS, look.values[BRIGHTNESS] - 0.06);
        look.set(SATURATION, look.values[SATURATION] - 0.15);
        look
    }

    pub fn dome(&self) -> bool {
        self.kind == DOME
    }

    /// Écart de déplacement entre les canaux de couleur.
    pub fn dispersion(&self) -> f64 {
        self.values[ABERRATION] * 0.8
    }

    fn set(&mut self, index: usize, value: f64) {
        if let Some((_, _, min, max, _)) = SLIDERS.get(index) {
            if value.is_finite() {
                self.values[index] = value.clamp(*min, *max);
            }
        }
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split('|');
        let on = parts.next()? == "1";
        let mut look = Self::preset(parts.next()?.parse().ok()?);
        look.on = on;
        for (i, value) in parts.next()?.split(',').enumerate() {
            look.set(i, value.parse().ok()?);
        }
        // Champ ajouté après coup : absent des anciens enregistrements.
        if let Some(auto) = parts.next().and_then(|a| a.parse::<u8>().ok()) {
            look.auto = auto.min(AUTO_NIGHT);
        }
        Some(look)
    }

    fn write(&self) -> String {
        let values: Vec<String> = self.values.iter().map(|v| v.to_string()).collect();
        format!(
            "{}|{}|{}|{}",
            self.on as u8,
            self.kind,
            values.join(","),
            self.auto.min(AUTO_NIGHT)
        )
    }

    /// Code à partager : l'aspect du verre, le mode automatique et le thème de l'application.
    /// Rien de personnel : ni compte, ni conversation.
    fn code(&self, theme: Option<&str>) -> String {
        format!("{CODE}{}|{}", self.write(), theme.unwrap_or(""))
    }

    /// Lit un code `FSG2:` (verre, mode auto, thème) ou l'ancien `FSG1:` (verre seul).
    fn from_code(text: &str) -> Option<(Self, Option<String>)> {
        let text = text.trim();
        if let Some(rest) = text.strip_prefix(OLD_CODE) {
            let mut look = Self::read(rest)?;
            look.on = true;
            return Some((look, None));
        }
        // Le thème est le dernier champ ; il peut être vide.
        let (head, theme) = text.strip_prefix(CODE)?.rsplit_once('|')?;
        let mut look = Self::read(head)?;
        look.on = true;
        let theme = THEMES
            .contains(&theme)
            .then(|| theme.to_owned());
        Some((look, theme))
    }

    pub fn load() -> Self {
        store()
            .and_then(|s| s.get_item(STORE).ok().flatten())
            .and_then(|text| Self::read(&text))
            .unwrap_or_else(|| Self::preset(0))
    }

    fn save(&self) {
        if let Some(store) = store() {
            let _ = store.set_item(STORE, &self.write());
        }
    }
}

fn store() -> Option<Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Thème de l'application actuellement posé sur `<html>`, s'il est connu.
fn theme_of(doc: &Document) -> Option<String> {
    let html = doc.document_element()?;
    let classes = html.get_attribute("class")?;
    classes
        .split_whitespace()
        .find(|c| THEMES.contains(c))
        .map(str::to_owned)
}

/// Applique un thème de l'application au mieux : classe sur `<html>` et choix retenu par
/// l'application dans son stockage local (`theme`). L'application peut réécrire le thème à la
/// prochaine synchronisation du compte : c'est un changement visuel local, sans effet durable.
fn apply_theme(doc: &Document, theme: &str) -> Result<(), JsValue> {
    if !THEMES.contains(&theme) {
        return Ok(());
    }
    if let Some(html) = doc.document_element() {
        let current = html.get_attribute("class").unwrap_or_default();
        let mut names: Vec<String> = current
            .split_whitespace()
            .filter(|c| !THEMES.contains(c))
            .map(str::to_owned)
            .collect();
        names.push(theme.to_owned());
        let _ = html.set_attribute("class", &names.join(" "));
    }
    if let Some(store) = store() {
        let _ = store.set_item(THEME_KEY, theme);
    }
    Ok(())
}

/// Préférence clair/sombre de Windows : résultat de `matchMedia`.
fn dark_media() -> Option<js_sys::Object> {
    let window = web_sys::window()?;
    let media: js_sys::Function = js_sys::Reflect::get(&window, &"matchMedia".into())
        .ok()?
        .dyn_into()
        .ok()?;
    let value = media
        .call1(&window, &JsValue::from_str("(prefers-color-scheme: dark)"))
        .ok()?;
    Some(value.unchecked_into::<js_sys::Object>())
}

/// Windows est-il en thème sombre ?
pub fn system_dark() -> bool {
    dark_media()
        .and_then(|media| js_sys::Reflect::get(&media, &"matches".into()).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Appelle `handler` quand Windows passe de clair à sombre, ou l'inverse.
pub fn listen_system_dark(handler: &js_sys::Function) -> Result<(), JsValue> {
    let Some(media) = dark_media() else {
        return Ok(());
    };
    let add: js_sys::Function =
        js_sys::Reflect::get(&media, &"addEventListener".into())?.dyn_into()?;
    add.call2(&media, &JsValue::from_str("change"), handler)?;
    Ok(())
}

/// Est-on la nuit, de 20 h à 8 h (heure locale) ?
pub fn night() -> bool {
    let hour = js_sys::Date::new_0().get_hours();
    !(8..20).contains(&hour)
}

/// État sombre demandé par le mode automatique de ce réglage.
/// `system_dark` : dernière préférence connue de Windows (clair/sombre).
pub fn auto_dark(look: &Look, system_dark: bool) -> bool {
    match look.auto {
        AUTO_SYSTEM => system_dark,
        AUTO_NIGHT => night(),
        _ => false,
    }
}

fn html(french: bool) -> String {
    let t = |fr: &'static str, en: &'static str| if french { fr } else { en };
    let kinds: String = KINDS
        .iter()
        .enumerate()
        .map(|(i, (name, fr, en, _))| {
            format!(
                "<label class=\"lg-kind\"><input type=\"radio\" name=\"lg-kind\" value=\"{i}\">\
   <span class=\"lg-scene\"><span data-lg-sample=\"{i}\">Aa</span></span>\
   <b>{name}</b><small>{}</small></label>",
                t(fr, en)
            )
        })
        .collect();
    let sliders: String = SLIDERS
 .iter()
        .enumerate()
        .map(|(i, (fr, en, min, max, step))| {
     format!(
         "<label class=\"lg-slider\"><span>{}<output data-lg-value=\"{i}\"></output></span>\
          <input type=\"range\" data-lg-key-index=\"{i}\" min=\"{min}\" max=\"{max}\" step=\"{step}\"></label>",
  t(fr, en)
     )
        })
        .collect();
    let follow = if mac() {
        t("Suivre macOS", "Follow macOS")
    } else {
        t("Suivre Windows", "Follow Windows")
    };
    format!(
        "<div class=\"lg-head\"><div>\
  <p class=\"text-muted-foreground text-xs font-semibold tracking-wide uppercase\">Liquid Glass</p>\
         <p class=\"text-muted-foreground mt-2 text-sm\">{}</p></div>\
         <button type=\"button\" role=\"switch\" class=\"lg-switch\" id=\"lg-on\" aria-label=\"Liquid Glass\"></button></div>\
         <div id=\"lg-options\"><div class=\"lg-kinds\" role=\"radiogroup\" aria-label=\"{}\">{kinds}</div>\
         <label class=\"lg-slider lg-auto\"><span>{}</span>\
         <select id=\"lg-auto\"><option value=\"0\">{}</option><option value=\"1\">{}</option><option value=\"2\">{}</option></select></label>\
         <details class=\"lg-more\"><summary>{}</summary>\
         <div class=\"lg-scene lg-large\"><span data-lg-sample=\"current\">{}</span></div>\
         <div class=\"lg-sliders\">{sliders}</div>\
         <button type=\"button\" class=\"lg-button\" id=\"lg-reset\">{}</button>\
         <div class=\"lg-share\"><button type=\"button\" class=\"lg-button\" id=\"lg-copy\">{}</button>\
         <input type=\"text\" id=\"lg-code\" spellcheck=\"false\" autocomplete=\"off\" aria-label=\"{}\" placeholder=\"{}\">\
  </div></details></div>",
        t(
     "L'app devient du verre et déforme en direct ce qui se trouve derrière elle.",
     "The app turns into glass and bends what is behind it, live."
        ),
 t("Type de verre", "Glass type"),
        t("Apparence automatique", "Automatic appearance"),
        t("Non", "Off"),
        follow,
        t("La nuit (20 h – 8 h)", "At night (8 pm – 8 am)"),
        t("Réglages avancés", "Advanced settings"),
 t("Aperçu", "Preview"),
               t("Rétablir les valeurs du type choisi", "Reset to the selected type"),
        t("Copier mon réglage", "Copy my settings"),
        t("Code d'un réglage à appliquer", "Settings code to apply"),
        t("Coller le code d'un autre réglage", "Paste a settings code"),
    )
}

/// L'application tourne-t-elle sur macOS ?
pub fn mac() -> bool {
    web_sys::window()
        .and_then(|w| w.navigator().platform().ok())
        .is_some_and(|p| p.contains("Mac"))
}

/// Interface en français, sauf si l'application est en anglais.
pub fn french(doc: &Document) -> bool {
    doc.document_element()
        .and_then(|h| h.get_attribute("lang"))
        .is_none_or(|lang| !lang.starts_with("en"))
}

/// Copie le code. S'il est impossible d'écrire dans le presse-papiers, l'affiche dans le champ.
fn copy(doc: &Document, code: String) -> Result<(), JsValue> {
    let button = doc.get_element_by_id("lg-copy").ok_or("lg-copy")?;
    let done = if french(doc) {
        "Réglage copié"
    } else {
        "Settings copied"
    };
    let ok = Closure::once_into_js(move || button.set_text_content(Some(done)));
    let (page, shown) = (doc.clone(), code.clone());
    let failed = Closure::once_into_js(move || {
        let field = page.get_element_by_id("lg-code");
        if let Some(field) = field.and_then(|f| f.dyn_into::<HtmlInputElement>().ok()) {
            field.set_value(&shown);
            field.select();
        }
    });
    let clipboard = web_sys::window().ok_or("window")?.navigator().clipboard();
    let promise = clipboard.write_text(&code);
    let then: web_sys::js_sys::Function =
        web_sys::js_sys::Reflect::get(&promise, &"then".into())?.dyn_into()?;
    then.call2(&promise, &ok, &failed)?;
    Ok(())
}

/// Ajoute la section sous le choix du thème, ou la retire quand on change d'onglet.
pub fn mount(doc: &Document, look: &Look) -> Result<(), JsValue> {
    let picker = doc.query_selector("[role=dialog] [data-slot=theme-selector]")?;
    let theme = match picker {
        Some(picker) => picker.closest("section")?,
        None => None,
    };
    let current = doc.get_element_by_id(ID);
    match (theme, current) {
        (Some(theme), Some(current)) if theme.parent_node() == current.parent_node() => {}
        (Some(theme), current) => {
            if let Some(current) = current {
                current.remove();
            }
            let section = doc.create_element("section")?;
            section.set_id(ID);
            section.set_class_name("border-border border-b pb-4 sm:pb-5");
            section.set_inner_html(&html(french(doc)));
            if let Some(parent) = theme.parent_node() {
                parent.insert_before(&section, theme.next_sibling().as_ref())?;
            }
            sync(doc, look)?;
        }
        (None, Some(current)) => current.remove(),
        (None, None) => {}
    }
    Ok(())
}

/// Affiche les réglages actuels dans la section.
fn sync(doc: &Document, look: &Look) -> Result<(), JsValue> {
    let Some(section) = doc.get_element_by_id(ID) else {
        return Ok(());
    };
    if let Some(switch) = section.query_selector("#lg-on")? {
        switch.set_attribute("aria-checked", if look.on { "true" } else { "false" })?;
    }
    if let Some(options) = section.query_selector("#lg-options")? {
        options.toggle_attribute_with_force("hidden", !look.on)?;
    }
    if let Some(reset) = section.query_selector("#lg-reset")? {
        let same = look.values == Look::preset(look.kind).values;
        reset.toggle_attribute_with_force("disabled", same)?;
    }
    if let Some(select) = section.query_selector("#lg-auto")? {
        let _ = js_sys::Reflect::set(
            &select,
            &"value".into(),
            &JsValue::from_str(&look.auto.min(AUTO_NIGHT).to_string()),
        );
    }
    let inputs = section.query_selector_all("input")?;
    for i in 0..inputs.length() {
        let Some(input) = inputs
            .item(i)
            .and_then(|n| n.dyn_into::<HtmlInputElement>().ok())
        else {
            continue;
        };
        match input
            .get_attribute("data-lg-key-index")
            .and_then(|k| k.parse::<usize>().ok())
        {
            Some(key) => {
                let value = look.values[key.min(COUNT - 1)];
                input.set_value(&value.to_string());
                if let Some(output) =
                    section.query_selector(&format!("[data-lg-value=\"{key}\"]"))?
                {
                    let step = SLIDERS[key.min(COUNT - 1)].4;
                    let digits = if step >= 1.0 {
                        0
                    } else if step < 0.01 {
                        3
                    } else {
                        2
                    };
                    output.set_text_content(Some(&format!("{value:.digits$}")));
                }
            }
            None if input.id() == "lg-code" => {}
            None => input.set_checked(input.value() == look.kind.to_string()),
        }
    }
    Ok(())
}

/// Écoute la section. Un seul abonnement, posé sur le document.
pub fn start(glass: Rc<Glass>) -> Result<(), JsValue> {
    let change = |glass: &Glass, look: Look| {
        look.save();
        glass.look.set(look);
        let done = sync(&glass.doc, &look).and_then(|_| glass.restyle());
        if let Err(e) = done {
            crate::desktop::report(&format!("erreur de réglage : {e:?}"));
        }
    };
    let inside = |e: &Event| -> Option<Element> {
        let target: Element = e.target()?.dyn_into().ok()?;
        target.closest(&format!("#{ID}")).ok()??;
        Some(target)
    };

    let g = glass.clone();
    listen(&glass.doc, "input", move |e: Event| {
        let Some(target) = inside(&e) else {
            return;
        };
        if target.id() == "lg-auto" {
            let auto = js_sys::Reflect::get(&target, &"value".into())
                .ok()
                .and_then(|v| v.as_string())
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(AUTO_OFF)
                .min(AUTO_NIGHT);
            let mut look = g.look.get();
            look.auto = auto;
            change(&g, look);
            return;
        }
        let Some(input) = target.dyn_into::<HtmlInputElement>().ok() else {
            return;
        };
        if input.id() == "lg-code" {
            if let Some((look, theme)) = Look::from_code(&input.value()) {
                input.set_value("");
                if let Some(theme) = theme {
                    if let Err(e) = apply_theme(&g.doc, &theme) {
                        crate::desktop::report(&format!("thème non appliqué : {e:?}"));
                    }
                }
                change(&g, look);
            }
            return;
        }
        let mut look = g.look.get();
        match input
            .get_attribute("data-lg-key-index")
            .and_then(|k| k.parse().ok())
        {
            Some(key) => look.set(key, input.value_as_number()),
            None => {
                let (reading, fps) = (look.values[READING], look.values[FPS]);
                look = Look::preset(input.value().parse().unwrap_or(0));
                // Choix personnels, indépendants du type de verre.
                look.values[READING] = reading;
                look.values[FPS] = fps;
                look.auto = g.look.get().auto;
            }
        }
        change(&g, look);
    })?;

    let g = glass.clone();
    listen(&glass.doc, "click", move |e: Event| {
        let Some(target) = inside(&e) else {
            return;
        };
        let within = |selector| target.closest(selector).ok().flatten().is_some();
        let mut look = g.look.get();
        if within("#lg-on") {
            look.on = !look.on;
            change(&g, look);
        } else if within("#lg-reset") {
            look.values = Look::preset(look.kind).values;
            change(&g, look);
        } else if within("#lg-copy") {
            let code = look.code(theme_of(&g.doc).as_deref());
            if let Err(e) = copy(&g.doc, code) {
                crate::desktop::report(&format!("copie impossible : {e:?}"));
            }
        } else if within("summary") {
            // L'aperçu n'a de taille qu'une fois la section dépliée.
            let _ = g.later();
        }
    })
}
