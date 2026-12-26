//! Liquid glass en Rust : réfraction (`backdrop-filter`) des panneaux posés sur le contenu.
//! Le fond en direct est dessiné par le composant `loader`, sous la page.
//! Inspiré de https://github.com/ybouane/liquidglass

mod addon;
mod chrome;
mod control;
mod desktop;
mod plate;
mod settings;

use plate::{Frame, Plate};
use settings::Look;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{prelude::*, Clamped, JsCast};
use web_sys::{
    js_sys, CanvasRenderingContext2d, Document, Element, HtmlCanvasElement, HtmlElement,
    HtmlImageElement, HtmlStyleElement, ImageData, MutationObserver, MutationObserverInit,
    ResizeObserver,
};

const FLOATING: &str = "[role=dialog],[role=alertdialog],[role=menu],[role=listbox],\
    [data-slot=popover-content],[data-slot=model-picker-panel]";
/// Plaques posées derrière les grandes surfaces, séparées de la page.
const PLATES: [(&str, &str); 2] = [
    ("[data-sidebar=sidebar]", "lg-plate-side"),
    ("main", "lg-plate-main"),
];
const BUBBLES: &str = "main .justify-end [class*='group-[.is-user]'].w-fit.rounded-2xl";
const CHIPS: &str = "main a[class*='bg-background/7']";
const FIELDS: &str = "textarea,[contenteditable=true]";
const SVG_NS: &str = "http://www.w3.org/2000/svg";
/// Rayon de la zone de saisie.
const CORNER: f64 = 40.0;

struct Glass {
    doc: Document,
    defs: Element,
    serial: Cell<u32>,
    resize: RefCell<Option<ResizeObserver>>,
    scheduled: Cell<bool>,
    plates: Vec<Plate>,
    photo: RefCell<Option<HtmlCanvasElement>>,
    /// Redessine les plaques une fois la taille stable.
    settle: RefCell<Option<js_sys::Function>>,
    timer: Cell<i32>,
    /// Le fond est capturé et réfracté en direct par l'application.
    live: Cell<bool>,
    /// Dernière image du verre en direct, affichée derrière le contenu.
    live_img: RefCell<Option<HtmlImageElement>>,
    /// Dernières positions envoyées.
    sent: RefCell<String>,
    settled: Cell<bool>,
    look: Cell<Look>,
    /// Windows est en thème sombre (préférence système, tenue à jour par l'écouteur).
    system_dark: Cell<bool>,
    /// Dernier état sombre appliqué par le mode automatique.
    dark: Cell<bool>,
    /// Feuille de style du verre, désactivée avec lui.
    style: HtmlStyleElement,
}

/// Distance signée à un rectangle arrondi centré (négative à l'intérieur).
fn sdf(x: f64, y: f64, hw: f64, hh: f64, r: f64) -> f64 {
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r
}

fn radius_of(el: &Element) -> f64 {
    web_sys::window()
        .and_then(|w| w.get_computed_style(el).ok().flatten())
        .and_then(|s| s.get_property_value("border-top-left-radius").ok())
        .and_then(|v| v.trim_end_matches("px").parse().ok())
        .unwrap_or(0.0)
}

impl Glass {
    /// Aspect effectif du verre : le mode automatique (Windows sombre ou la nuit) adoucit
    /// les valeurs rendues, sans changer les curseurs de la personne.
    fn current(&self) -> Look {
        let look = self.look.get();
        let dark = settings::auto_dark(&look, self.system_dark.get());
        self.dark.set(dark);
        look.effective(dark)
    }

    /// Déplacement en pixels au point (x, y), même calcul que le shader d'origine
    /// (verre biconvexe : réfraction à l'entrée et à la sortie).
    fn refraction(x: f64, y: f64, hw: f64, hh: f64, r: f64, look: &Look) -> (f64, f64) {
        let (power, bevel) = (
            look.values[settings::REFRACTION],
            look.values[settings::BEVEL],
        );
        let t = (-sdf(x, y, hw, hh, r) / bevel).clamp(0.0, 1.0);
        let depth = t * t * (3.0 - 2.0 * t);
        if look.dome() {
            // Loupe : grossissement vers le centre, borné sur les très grandes surfaces.
            let pull = power * depth * 0.35 * (300.0 / hw.max(hh)).min(1.0);
            return (-x * pull, -y * pull);
        }
        let height = |x: f64, y: f64| {
            let d = (-sdf(x, y, hw, hh, r)).clamp(0.0, bevel);
            (d * (2.0 * bevel - d)).sqrt()
        };
        let gx = (height(x + 2.0, y) - height(x - 2.0, y)) / 4.0;
        let gy = (height(x, y + 2.0) - height(x, y - 2.0)) / 4.0;
        let bend = (1.0 - 1.0 / 1.5) * (2.0 + 0.5 * height(x, y) / bevel) * power * 30.0;
        let pull = depth * power * 4.0;
        (gx * bend - x / hw * pull, gy * bend - y / hh * pull)
    }

    /// Carte de déplacement (rouge = horizontal, vert = vertical, 128 = aucun)
    /// et échelle à donner au filtre.
    fn displacement_map(
        &self,
        w: u32,
        h: u32,
        r: f64,
        look: &Look,
    ) -> Result<(String, f64), JsValue> {
        // Demi-résolution pour les grands panneaux, le navigateur l'agrandit.
        let step = match w * h {
            0..=300_000 => 1,
            300_001..=1_000_000 => 2,
            _ => 3,
        };
        let (mw, mh) = (w.div_ceil(step), h.div_ceil(step));
        let (hw, hh) = (w as f64 / 2.0, h as f64 / 2.0);
        let moves: Vec<(f64, f64)> = (0..mw * mh)
            .map(|i| {
                let x = ((i % mw) as f64 + 0.5) * w as f64 / mw as f64 - hw;
                let y = ((i / mw) as f64 + 0.5) * h as f64 / mh as f64 - hh;
                Self::refraction(x, y, hw, hh, r, look)
            })
            .collect();
        let max = moves
            .iter()
            .fold(1.0f64, |m, (x, y)| m.max(x.abs()).max(y.abs()));
        let encode = |v: f64| (128.0 + v / max * 127.0).round() as u8;
        let px: Vec<u8> = moves
            .iter()
            .flat_map(|&(x, y)| [encode(x), encode(y), 128, 255])
            .collect();
        let canvas: HtmlCanvasElement = self.doc.create_element("canvas")?.dyn_into()?;
        canvas.set_width(mw);
        canvas.set_height(mh);
        let ctx: CanvasRenderingContext2d =
            canvas.get_context("2d")?.ok_or("canvas 2d")?.dyn_into()?;
        let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&px), mw, mh)?;
        ctx.put_image_data(&data, 0.0, 0.0)?;
        Ok((canvas.to_data_url()?, max * 255.0 / 127.0))
    }
    fn node(
        &self,
        parent: &Element,
        tag: &str,
        attrs: &[(&str, &str)],
    ) -> Result<Element, JsValue> {
        let e = self.doc.create_element_ns(Some(SVG_NS), tag)?;
        for (name, value) in attrs {
            e.set_attribute(name, value)?;
        }
        parent.append_child(&e)?;
        Ok(e)
    }

    fn filter(&self, id: &str, w: u32, h: u32, r: f64, look: &Look) -> Result<(), JsValue> {
        let (ws, hs) = (w.to_string(), h.to_string());
        let (map, scale) = self.displacement_map(w, h, r, look)?;
        let f = self.node(
            &self.defs,
            "filter",
            &[
                ("id", id),
                ("filterUnits", "userSpaceOnUse"),
                ("x", "0"),
                ("y", "0"),
                ("width", &ws),
                ("height", &hs),
                ("color-interpolation-filters", "sRGB"),
            ],
        )?;
        self.node(
            &f,
            "feImage",
            &[
                ("href", &map),
                ("x", "0"),
                ("y", "0"),
                ("width", &ws),
                ("height", &hs),
                ("preserveAspectRatio", "none"),
                ("result", "map"),
            ],
        )?;
        // Aberration chromatique : déplacement légèrement différent par canal.
        for (channel, amount, matrix) in [
            (
                "r",
                scale * (1.0 - look.dispersion()),
                "1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0",
            ),
            ("g", scale, "0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0"),
            (
                "b",
                scale * (1.0 + look.dispersion()),
                "0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0",
            ),
        ] {
            let moved = format!("d{channel}");
            let amount = format!("{amount:.2}");
            self.node(
                &f,
                "feDisplacementMap",
                &[
                    ("in", "SourceGraphic"),
                    ("in2", "map"),
                    ("scale", &amount),
                    ("xChannelSelector", "R"),
                    ("yChannelSelector", "G"),
                    ("result", &moved),
                ],
            )?;
            self.node(
                &f,
                "feColorMatrix",
                &[
                    ("in", &moved),
                    ("type", "matrix"),
                    ("values", matrix),
                    ("result", channel),
                ],
            )?;
        }
        self.node(
            &f,
            "feBlend",
            &[
                ("in", "r"),
                ("in2", "g"),
                ("mode", "screen"),
                ("result", "rg"),
            ],
        )?;
        self.node(
            &f,
            "feBlend",
            &[("in", "rg"), ("in2", "b"), ("mode", "screen")],
        )?;
        Ok(())
    }

    /// `blur` : flou de ce qui passe sous le panneau, en pixels.
    fn apply(&self, el: &HtmlElement, kind: &str, look: &Look, blur: f64) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("window")?;
        let (w, h) = (
            el.offset_width().max(0) as u32,
            el.offset_height().max(0) as u32,
        );
        let full = kind == "floating"
            && w as f64 >= window.inner_width()?.as_f64().unwrap_or(0.0) * 0.95
            && h as f64 >= window.inner_height()?.as_f64().unwrap_or(0.0) * 0.95;
        if w < 8 || h < 8 {
            return Ok(());
        }
        if el.get_attribute("data-lg").as_deref() != Some(kind) {
            el.set_attribute("data-lg", kind)?;
            if let Some(observer) = self.resize.borrow().as_ref() {
                observer.observe(el);
            }
        }
        let corner = if kind == "composer" {
            CORNER
        } else {
            radius_of(el)
        };
        let r = corner.min(w.min(h) as f64 / 2.0);
        let key = format!("{w}x{h}x{r:.0}{full}");
        if el.get_attribute("data-lg-key").as_deref() == Some(&key) {
            return Ok(());
        }
        // Déjà en verre : l'ancien filtre suffit tant que la taille change.
        if el.has_attribute("data-lg-id") && !self.settled.get() {
            return self.later();
        }
        let blur = blur + look.values[settings::BLUR] * 24.0;
        let tone = format!(
            " saturate({:.2}) brightness({:.2})",
            1.0 + look.values[settings::SATURATION],
            1.0 + look.values[settings::BRIGHTNESS]
        );
        let tone = if tone == " saturate(1.00) brightness(1.00)" {
            String::new()
        } else {
            tone
        };
        // Plein écran : aucun bord visible, donc un simple flou.
        let value = if full {
            el.remove_attribute("data-lg-id")?;
            format!("blur({}px) saturate(1.4){tone}", blur.max(24.0))
        } else {
            self.serial.set(self.serial.get() + 1);
            let id = format!("lg-{}", self.serial.get());
            self.filter(&id, w, h, r, look)?;
            el.set_attribute("data-lg-id", &id)?;
            if blur < 0.1 {
                format!("url(#{id}){tone}")
            } else {
                format!("blur({blur:.1}px) url(#{id}){tone}")
            }
        };
        el.style()
            .set_property_with_priority("backdrop-filter", &value, "important")?;
        el.set_attribute("data-lg-key", &key)
    }

    /// Zone de saisie : premier parent nettement arrondi du champ de texte.
    fn composer(&self, field: Element) -> Option<HtmlElement> {
        if field.closest("[role=dialog]").ok()?.is_some() {
            return None;
        }
        let mut current = field.parent_element();
        for _ in 0..6 {
            let el = current?;
            if radius_of(&el) >= 16.0 {
                return el.dyn_into().ok();
            }
            current = el.parent_element();
        }
        None
    }

    fn all(&self, selector: &str) -> Result<Vec<HtmlElement>, JsValue> {
        let list = self.doc.query_selector_all(selector)?;
        Ok((0..list.length())
            .filter_map(|i| list.item(i)?.dyn_into().ok())
            .collect())
    }

    /// Aligne chaque plaque sur la surface qu'elle habille.
    fn plates(&self) -> Result<(), JsValue> {
        let photo = self.photo.borrow();
        let photo = photo.as_ref();
        if photo.is_none() && !self.live.get() {
            return Ok(());
        }
        let window = web_sys::window().ok_or("window")?;
        let size = (
            window.inner_width()?.as_f64().unwrap_or(0.0),
            window.inner_height()?.as_f64().unwrap_or(0.0),
        );
        let mut draft = false;
        for plate in &self.plates {
            let Some(el) = self.doc.query_selector(plate.target)? else {
                plate.hide()?;
                continue;
            };
            if !el.has_attribute("data-lg-watch") {
                el.set_attribute("data-lg-watch", "")?;
                if let Some(observer) = self.resize.borrow().as_ref() {
                    observer.observe(&el);
                }
            }
            let r = el.get_bounding_client_rect();
            draft |= plate.place(
                photo,
                Frame {
                    left: r.left().round(),
                    top: r.top().round(),
                    width: r.width().round(),
                    height: r.height().round(),
                    window: size,
                },
                &self.current(),
            )?;
        }
        if draft {
            self.later()?;
        }
        Ok(())
    }

    /// Envoie au rendu en direct la place de chaque plaque, de l'arrière vers l'avant.
    fn send_layout(&self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("window")?;
        let ratio = window.device_pixel_ratio();
        let mut list = String::new();
        let mut add = |el: &Element, radius: f64| {
            let r = el.get_bounding_client_rect();
            if r.width() > 1.0 && r.height() > 1.0 {
                let v = [r.left(), r.top(), r.width(), r.height(), radius];
                let v: Vec<String> = v.iter().map(|n| format!("{:.1}", n * ratio)).collect();
                list += &v.join(",");
                list.push(';');
            }
        };
        for (target, _) in PLATES {
            if let Some(el) = self.doc.query_selector(target)? {
                add(&el, self.current().values[settings::RADIUS]);
            }
        }
        for el in self.all("[data-lg=composer],[data-lg=chip]")? {
            add(&el, radius_of(&el));
        }
        // Thème sombre : le texte est clair.
        let text = self
            .doc
            .body()
            .and_then(|b| window.get_computed_style(&b).ok().flatten())
            .and_then(|s| s.get_property_value("color").ok())
            .unwrap_or_default();
        let red = text
            .split(|c: char| !c.is_ascii_digit())
            .find_map(|n| n.parse::<u32>().ok())
            .unwrap_or(255);
        let look = self.current();
        let v = |i: usize| look.values[i];
        let layout = format!(
            "1,{},{},{ratio},{},{:.3},{:.3},{:.3},{:.3},{:.3},{},{:.3}|{list}",
            (red > 127) as u8,
            v(settings::FPS),
            v(settings::REFRACTION),
            v(settings::BLUR) * 40.0 * ratio,
            look.dispersion(),
            v(settings::BEVEL) * ratio,
            v(settings::SATURATION),
            v(settings::BRIGHTNESS),
            look.dome() as u8,
            v(settings::READING),
        );
        self.send(layout);
        Ok(())
    }

    fn send(&self, layout: String) {
        if *self.sent.borrow() != layout {
            desktop::layout(&layout);
            *self.sent.borrow_mut() = layout;
        }
    }

    /// Reporte les réglages dans la feuille de style.
    fn dress(&self) -> Result<(), JsValue> {
        let look = self.current();
        let html = self.doc.document_element().ok_or("html")?;
        html.toggle_attribute_with_force("data-lg-on", look.on)?;
        self.style.set_disabled(!look.on);
        let v = |i: usize| look.values[i];
        // Le fond en direct est déjà adouci : il demande moins de teinte.
        let (side, main) = if self.live.get() {
            (28.0, 36.0)
        } else {
            (42.0, 46.0)
        };
        let read = v(settings::READING) * 40.0;
        let style = html.unchecked_ref::<HtmlElement>().style();
        for (name, value) in [
            (
                "--lg-light",
                format!("{:.2}", 0.6 + 8.0 * v(settings::EDGE)),
            ),
            ("--lg-shadow", format!("{:.2}", v(settings::SHADOW))),
            ("--lg-radius", format!("{}px", v(settings::RADIUS))),
            ("--lg-tint-side", format!("{:.0}%", side + read)),
            ("--lg-tint-main", format!("{:.0}%", main + read)),
        ] {
            style.set_property(name, &value)?;
        }
        Ok(())
    }

    /// Un réglage a changé : tout le verre est à refaire.
    fn restyle(&self) -> Result<(), JsValue> {
        self.dress()?;
        for el in self.all("[data-lg-key]")? {
            el.remove_attribute("data-lg-key")?;
        }
        for plate in &self.plates {
            plate.refresh();
        }
        self.scan()
    }

    /// Verre désactivé : la page retrouve ses surfaces d'origine.
    fn undress(&self) -> Result<(), JsValue> {
        for el in self.all("[data-lg]")? {
            for name in ["data-lg", "data-lg-id", "data-lg-key"] {
                el.remove_attribute(name)?;
            }
            el.style().remove_property("backdrop-filter")?;
        }
        self.sweep()?;
        if self.live.get() {
            self.send("0".into());
        }
        Ok(())
    }

    /// Reporte les calculs lourds à la fin du redimensionnement.
    fn later(&self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("window")?;
        if let Some(settle) = self.settle.borrow().as_ref() {
            window.clear_timeout_with_handle(self.timer.get());
            self.timer
                .set(window.set_timeout_with_callback_and_timeout_and_arguments_0(settle, 140)?);
        }
        Ok(())
    }

    /// Affiche la photo une fois décodée, puis lance le balayage qui dessine les plaques.
    fn show_photo(self: Rc<Self>, url: &str, frame: js_sys::Function) -> Result<(), JsValue> {
        let image = HtmlImageElement::new()?;
        let (g, img, link) = (self, image.clone(), url.to_owned());
        let loaded = Closure::once_into_js(move || {
            let show = || -> Result<(), JsValue> {
                let photo: HtmlElement = g.doc.create_element("div")?.dyn_into()?;
                photo.set_id("lg-photo");
                photo
                    .style()
                    .set_property("background-image", &format!("url(\"{link}\")"))?;
                *g.photo.borrow_mut() = Some(plate::reduce(&g.doc, &img)?);
                g.doc.body().ok_or("body")?.append_child(&photo)?;
                g.plates()?;
                g.doc
                    .document_element()
                    .ok_or("html")?
                    .set_attribute("data-lg-photo", "")?;
                web_sys::window()
                    .ok_or("window")?
                    .request_animation_frame(&frame)?;
                Ok(())
            };
            if let Err(e) = show() {
                desktop::report(&format!("fond non affiché : {e:?}"));
            }
        });
        image.set_onload(Some(loaded.unchecked_ref()));
        image.set_src(url);
        Ok(())
    }

    fn scan(&self) -> Result<(), JsValue> {
        // Les réglages affichent les valeurs choisies ; le rendu utilise l'aspect effectif.
        let own = self.look.get();
        let look = self.current();
        settings::mount(&self.doc, &own)?;
        addon::mount(&self.doc)?;
        control::mount(&self.doc)?;
        if !look.on {
            return self.undress();
        }
        for el in self.all("[data-lg-sample]")? {
            let own = el
                .get_attribute("data-lg-sample")
                .and_then(|k| k.parse().ok());
            self.apply(&el, "sample", &own.map_or(look, Look::preset), 0.0)?;
        }
        self.plates()?;
        for (selector, kind) in [(BUBBLES, "bubble"), (CHIPS, "chip")] {
            for el in self.all(selector)? {
                // Un très long message garde un fond simple : la carte serait trop lourde.
                if el.offset_height() <= 700 {
                    self.apply(&el, kind, &look, 0.0)?;
                }
            }
        }
        for el in self.all(FLOATING)? {
            // Un panneau dans un panneau garde un fond simple.
            let nested = el
                .parent_element()
                .and_then(|p| p.closest(FLOATING).ok().flatten())
                .is_some();
            if !nested {
                self.apply(&el, "floating", &look, 6.0)?;
            }
        }
        for field in self.all(FIELDS)? {
            if let Some(el) = self.composer(field.into()) {
                self.apply(&el, "composer", &look, 0.0)?;
                if let Some(bar) = el.closest(".app-composer-bar")? {
                    let height = format!("{}px", bar.get_bounding_client_rect().height().round());
                    if let Some(html) = self.doc.document_element() {
                        html.unchecked_ref::<HtmlElement>()
                            .style()
                            .set_property("--lg-composer", &height)?;
                    }
                }
            }
        }
        if self.live.get() {
            self.send_layout()?;
        }
        self.sweep()
    }

    /// Supprime les filtres des panneaux disparus ou redimensionnés.
    fn sweep(&self) -> Result<(), JsValue> {
        let filters = self.defs.children();
        for i in (0..filters.length()).rev() {
            if let Some(f) = filters.item(i) {
                let used = format!("[data-lg-id=\"{}\"]", f.id());
                if self.doc.query_selector(&used)?.is_none() {
                    f.remove();
                }
            }
        }
        Ok(())
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("window")?;
    let doc = window.document().ok_or("document")?;
    let body = doc.body().ok_or("body")?;

    let base = doc.create_element("style")?;
    base.set_text_content(Some(include_str!("base.css")));
    doc.head().ok_or("head")?.append_child(&base)?;
    let style: HtmlStyleElement = doc.create_element("style")?.dyn_into()?;
    style.set_text_content(Some(include_str!("style.css")));
    doc.head().ok_or("head")?.append_child(&style)?;

    let svg = doc.create_element_ns(Some(SVG_NS), "svg")?;
    svg.set_attribute("style", "position:absolute;width:0;height:0")?;
    svg.set_attribute("aria-hidden", "true")?;
    let defs = doc.create_element_ns(Some(SVG_NS), "defs")?;
    svg.append_child(&defs)?;
    body.append_child(&svg)?;

    desktop::start()?;
    chrome::start(&doc)?;

    let plates = PLATES
        .iter()
        .map(|(target, id)| Plate::new(&doc, target, id))
        .collect::<Result<Vec<_>, _>>()?;

    let glass = Rc::new(Glass {
        doc,
        defs,
        serial: Cell::new(0),
        resize: RefCell::new(None),
        scheduled: Cell::new(false),
        plates,
        photo: RefCell::new(None),
        settle: RefCell::new(None),
        timer: Cell::new(0),
        live: Cell::new(false),
        live_img: RefCell::new(None),
        sent: RefCell::default(),
        settled: Cell::new(false),
        look: Cell::new(Look::load()),
        system_dark: Cell::new(settings::system_dark()),
        dark: Cell::new(false),
        style,
    });

    glass.dress()?;
    settings::start(glass.clone())?;
    addon::start(&glass.doc)?;
    control::start(&glass.doc)?;

    // Apparence automatique : Windows passe en sombre ou en clair.
    let g = glass.clone();
    let media_change = Closure::<dyn FnMut()>::new(move || {
        let dark = settings::system_dark();
        if g.system_dark.replace(dark) != dark {
            let look = g.look.get();
            if look.auto == settings::AUTO_SYSTEM && look.on {
                if let Err(e) = g.restyle() {
                    desktop::report(&format!("erreur d'apparence automatique : {e:?}"));
                }
            }
        }
    });
    let media_handler: &js_sys::Function = media_change.as_ref().unchecked_ref();
    let _ = settings::listen_system_dark(media_handler);
    media_change.forget();

    // Apparence automatique : la nuit tombe ou se lève (vérifié chaque minute).
    let g = glass.clone();
    let clock = Closure::<dyn FnMut()>::new(move || {
        let look = g.look.get();
        if look.auto == settings::AUTO_NIGHT && look.on && g.dark.get() != settings::night() {
            if let Err(e) = g.restyle() {
                desktop::report(&format!("erreur d'apparence automatique : {e:?}"));
            }
        }
    });
    let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
        clock.as_ref().unchecked_ref(),
        60_000,
    );
    clock.forget();

    let g = glass.clone();
    let frame = Closure::<dyn FnMut()>::new(move || {
        g.scheduled.set(false);
        if let Err(e) = g.scan() {
            desktop::report(&format!("erreur de panneau : {e:?}"));
        }
    });
    let frame: js_sys::Function = frame.into_js_value().unchecked_into();

    // Un seul balayage par image, même pendant l'écriture d'une réponse.
    let (g, f, win) = (glass.clone(), frame.clone(), window.clone());
    let schedule = Closure::<dyn FnMut()>::new(move || {
        if !g.scheduled.replace(true) {
            let _ = win.request_animation_frame(&f);
        }
    })
    .into_js_value();
    let schedule: &js_sys::Function = schedule.unchecked_ref();

    *glass.resize.borrow_mut() = Some(ResizeObserver::new(schedule)?);
    let options = MutationObserverInit::new();
    options.set_child_list(true);
    options.set_subtree(true);
    MutationObserver::new(schedule)?.observe_with_options(&body, &options)?;

    // Changement de thème.
    let theme = MutationObserverInit::new();
    theme.set_attributes(true);
    theme.set_attribute_filter(&js_sys::Array::of1(&"class".into()));
    let html = window
        .document()
        .and_then(|d| d.document_element())
        .ok_or("html")?;
    MutationObserver::new(schedule)?.observe_with_options(&html, &theme)?;

    // Fin d'un redimensionnement : plaques recalculées en pleine définition.
    let g = glass.clone();
    let settle = Closure::<dyn FnMut()>::new(move || {
        g.settled.set(true);
        if let Err(e) = g.scan() {
            desktop::report(&format!("erreur de panneau : {e:?}"));
        }
        g.settled.set(false);
        if let Some(photo) = g.photo.borrow().as_ref() {
            for plate in &g.plates {
                if let Err(e) = plate.sharpen(photo, &g.current()) {
                    desktop::report(&format!("erreur de plaque : {e:?}"));
                }
            }
        }
    });
    *glass.settle.borrow_mut() = Some(settle.into_js_value().unchecked_into());

    let (g, f) = (glass.clone(), frame.clone());
    desktop::on_wallpaper(move |url| {
        if let Err(e) = g.clone().show_photo(&url, f.clone()) {
            desktop::report(&format!("fond non affiché : {e:?}"));
        }
    });
    // Images du verre en direct : un calque derrière la page, que le verre réfracte.
    let g = glass.clone();
    desktop::on_frame(move |url| {
        if url.is_empty() {
            return;
        }
        let mut slot = g.live_img.borrow_mut();
        if slot.is_none() {
            let Ok(img) = HtmlImageElement::new() else {
                return;
            };
            img.set_id("lg-live");
            let _ = img.set_attribute("alt", "");
            if let Some(body) = g.doc.body() {
                let _ = body.append_child(&img);
            }
            *slot = Some(img);
        }
        if let Some(img) = slot.as_ref() {
            img.set_src(url);
        }
    });
    let (g, f, win) = (glass.clone(), frame.clone(), window.clone());
    let started = desktop::live(move |ready| {
        if !ready {
            if let Err(e) = desktop::wallpaper() {
                desktop::report(&format!("fond non demandé : {e:?}"));
            }
            return;
        }
        g.live.set(true);
        if let Some(html) = g.doc.document_element() {
            let _ = html.set_attribute("data-lg-photo", "");
            let _ = html.set_attribute("data-lg-live", "");
        }
        let _ = g.dress();
        let _ = win.request_animation_frame(&f);
    });
    if let Err(e) = started {
        desktop::report(&format!("verre en direct non demandé : {e:?}"));
    }
    window.request_animation_frame(&frame)?;
    desktop::ready();
    Ok(())
}
