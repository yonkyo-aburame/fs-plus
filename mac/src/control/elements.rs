//! Boutons, champs et liens de l'application au premier plan, tels que macOS les décrit
//! aux lecteurs d'écran (API Accessibilité). Leur position exacte évite à l'IA de viser à l'œil.

use super::desk::{self, View};
use super::ffi::{self, cf, function, CFDictionaryRef, CFStringRef, CFTypeRef, CGPoint, CGSize};
use super::Outcome;
use std::ptr;
use std::sync::OnceLock;

const MAX: usize = 150;
/// Limites du parcours de l'arbre d'accessibilité.
const MAX_NODES: usize = 500;
const MAX_DEPTH: usize = 12;
/// Longueur maximale du texte renvoyé par `read`.
const TEXT_MAX: usize = 8_000;

const ACCESSIBILITY: &str = "Accessibility permission is missing for FS Plus. Enable it in \
    System Settings > Privacy & Security > Accessibility, then try again.";

type AxElement = *mut std::ffi::c_void;

type TrustedFn = unsafe extern "C" fn() -> u8;
type TrustedOptionsFn = unsafe extern "C" fn(CFDictionaryRef) -> u8;
type CreateAppFn = unsafe extern "C" fn(i32) -> AxElement;
type CopyAttrFn = unsafe extern "C" fn(AxElement, CFStringRef, *mut CFTypeRef) -> i32;
type SetAttrFn = unsafe extern "C" fn(AxElement, CFStringRef, CFTypeRef) -> i32;
type PerformFn = unsafe extern "C" fn(AxElement, CFStringRef) -> i32;
type ValueGetFn = unsafe extern "C" fn(CFTypeRef, i32, *mut std::ffi::c_void) -> u8;

struct Ax {
    trusted: TrustedFn,
    trusted_with_options: TrustedOptionsFn,
    create_app: CreateAppFn,
    copy_attr: CopyAttrFn,
    set_attr: SetAttrFn,
    perform: PerformFn,
    value_get: ValueGetFn,
    trust_prompt_key: CFTypeRef,
}

unsafe impl Send for Ax {}
unsafe impl Sync for Ax {}

static AX: OnceLock<Option<Ax>> = OnceLock::new();

fn ax() -> Option<&'static Ax> {
    AX.get_or_init(|| unsafe {
        Some(Ax {
            trusted: function("AXIsProcessTrusted")?,
            trusted_with_options: function("AXIsProcessTrustedWithOptions")?,
            create_app: function("AXUIElementCreateApplication")?,
            copy_attr: function("AXUIElementCopyAttributeValue")?,
            set_attr: function("AXUIElementSetAttributeValue")?,
            perform: function("AXUIElementPerformAction")?,
            value_get: function("AXValueGetValue")?,
            trust_prompt_key: ffi::constant("kAXTrustedCheckOptionPrompt"),
        })
    })
    .as_ref()
}

/// L'autorisation « Accessibilité » est-elle accordée ?
pub fn trusted() -> bool {
    ax().map(|a| unsafe { (a.trusted)() != 0 }).unwrap_or(false)
}

/// Demande l'autorisation « Accessibilité » (macOS ouvre ses réglages).
pub fn request_trust() {
    let (Some(a), Some(cf)) = (ax(), cf()) else {
        return;
    };
    unsafe {
        if a.trust_prompt_key.is_null() {
            return;
        }
        let keys: [CFTypeRef; 1] = [a.trust_prompt_key];
        let values: [CFTypeRef; 1] = [cf.boolean_true];
        let options = cf.dictionary(&keys, &values);
        if !options.is_null() {
            let _ = (a.trusted_with_options)(options);
            cf.release(options);
        }
    }
}

// --- Éléments lisibles -------------------------------------------------------------------

/// Un bouton, champ ou lien lisible de l'application au premier plan.
#[derive(Clone)]
pub struct Found {
    pub kind: &'static str,
    pub name: String,
    pub point: CGPoint,
    pub enabled: bool,
    pub window: String,
}

/// Minuscules sans accents, pour comparer des libellés.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let plain = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
            'æ' => "ae",
            'ç' => "c",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ñ' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
            'œ' => "oe",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'ý' | 'ÿ' => "y",
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push_str(plain);
    }
    out
}

fn kind_of(role: &str) -> Option<&'static str> {
    match role {
        "AXButton" => Some("button"),
        "AXCheckBox" => Some("checkbox"),
        "AXRadioButton" => Some("radio"),
        "AXTextField" | "AXTextArea" | "AXSearchField" | "AXSecureTextField" | "AXComboBox" => {
            Some("field")
        }
        "AXLink" => Some("link"),
        "AXPopUpButton" | "AXMenuButton" | "AXMenuItem" => Some("menu"),
        "AXRow" => Some("item"),
        "AXSlider" => Some("slider"),
        _ => None,
    }
}

unsafe fn copy(element: AxElement, attr: &str) -> Option<CFTypeRef> {
    let (a, cf) = (ax()?, cf()?);
    let key = cf.string(attr);
    if key.is_null() {
        return None;
    }
    let mut value: CFTypeRef = ptr::null();
    let status = (a.copy_attr)(element, key, &mut value);
    cf.release(key);
    (status == 0 && !value.is_null()).then_some(value)
}

unsafe fn string_attr(element: AxElement, attr: &str) -> Option<String> {
    let cf = cf()?;
    let value = copy(element, attr)?;
    let text = cf.text(value);
    cf.release(value);
    text
}

unsafe fn size_attr(element: AxElement, attr: &str, size: bool) -> Option<CGPoint> {
    let (a, cf) = (ax()?, cf()?);
    let value = copy(element, attr)?;
    let mut out = CGPoint::default();
    let ok = if size {
        let mut s = CGSize::default();
        let ok = (a.value_get)(value, 2, &mut s as *mut _ as *mut std::ffi::c_void) != 0;
        out = CGPoint {
            x: s.width,
            y: s.height,
        };
        ok
    } else {
        (a.value_get)(value, 1, &mut out as *mut _ as *mut std::ffi::c_void) != 0
    };
    cf.release(value);
    ok.then_some(out)
}

unsafe fn enabled(element: AxElement) -> bool {
    let Some(cf) = cf() else {
        return true;
    };
    let Some(value) = copy(element, "AXEnabled") else {
        return true;
    };
    let on = cf.bool_value(value).unwrap_or(true);
    cf.release(value);
    on
}

fn label_of(element: AxElement) -> String {
    unsafe {
        for attr in [
            "AXTitle",
            "AXDescription",
            "AXPlaceholderValue",
            "AXHelp",
            "AXValue",
        ] {
            if let Some(text) = string_attr(element, attr) {
                let clean = text.trim();
                if !clean.is_empty() {
                    return clean.chars().take(80).collect();
                }
            }
        }
    }
    String::new()
}

unsafe fn describe(element: AxElement, kind: &'static str) -> Option<Found> {
    let pos = size_attr(element, "AXPosition", false)?;
    let dim = size_attr(element, "AXSize", true)?;
    if dim.x <= 0.0 || dim.y <= 0.0 {
        return None;
    }
    let name = label_of(element);
    if name.trim().is_empty() && kind != "field" {
        return None;
    }
    Some(Found {
        kind,
        name,
        point: CGPoint {
            x: pos.x + dim.x / 2.0,
            y: pos.y + dim.y / 2.0,
        },
        enabled: enabled(element),
        window: String::new(),
    })
}

struct Tree {
    elements: Vec<Found>,
    texts: Vec<String>,
    visited: usize,
}

unsafe fn walk(element: AxElement, depth: usize, tree: &mut Tree) {
    if depth > MAX_DEPTH || tree.visited >= MAX_NODES || element.is_null() {
        return;
    }
    tree.visited += 1;
    let role = string_attr(element, "AXRole").unwrap_or_default();
    if let Some(kind) = kind_of(&role) {
        if let Some(found) = describe(element, kind) {
            tree.elements.push(found);
        }
    }
    if matches!(role.as_str(), "AXStaticText" | "AXTextArea" | "AXTextField") {
        if let Some(text) = string_attr(element, "AXValue") {
            let clean = text.trim().to_string();
            if !clean.is_empty() && tree.texts.len() < 60 && !tree.texts.contains(&clean) {
                tree.texts.push(clean);
            }
        }
    }
    if let Some(children) = copy(element, "AXChildren") {
        if let Some(cf) = cf() {
            let count = cf.array_count(children).min(MAX_NODES);
            for i in 0..count {
                let child = cf.array_get(children, i) as AxElement;
                if !child.is_null() {
                    walk(child, depth + 1, tree);
                }
            }
            cf.release(children);
        }
    }
}

/// Arbre de l'application au premier plan.
fn scan() -> Outcome<(i32, String, Tree)> {
    if !trusted() {
        return Err(ACCESSIBILITY.into());
    }
    let api = ax().ok_or("Accessibility is unavailable on this Mac.")?;
    let (pid, name, _) = super::input::frontmost_app();
    unsafe {
        let app = (api.create_app)(pid);
        if app.is_null() {
            return Err(ACCESSIBILITY.into());
        }
        let mut tree = Tree {
            elements: Vec::new(),
            texts: Vec::new(),
            visited: 0,
        };
        walk(app, 0, &mut tree);
        let cf = cf();
        if let Some(cf) = cf {
            cf.release(app);
        }
        Ok((pid, name, tree))
    }
}

fn window_title(pid: i32, app_name: &str) -> String {
    desk::windows()
        .into_iter()
        .find(|w| w.pid == pid)
        .map(|w| w.title)
        .unwrap_or_else(|| app_name.to_string())
}

pub fn list(view: &View) -> std::result::Result<String, String> {
    let (pid, app_name, tree) = scan()?;
    let title = window_title(pid, &app_name);
    let mut lines = vec![format!("Window: {title}")];
    for item in &tree.elements {
        let Some((x, y)) = view.inside(item.point) else {
            continue;
        };
        if lines.len() > MAX {
            lines.push("… more elements not listed".into());
            break;
        }
        lines.push(format!("{}{}", short(item, Some((x, y))), disabled(item)));
    }
    if lines.len() == 1 {
        return Ok("Nothing readable in this window: use the screenshot.".into());
    }
    Ok(lines.join("\n"))
}

fn disabled(item: &Found) -> &'static str {
    if item.enabled {
        ""
    } else {
        " (disabled)"
    }
}

fn short(item: &Found, at: Option<(i32, i32)>) -> String {
    match at {
        Some((x, y)) => format!("{} \"{}\" ({x}, {y})", item.kind, item.name),
        None => format!(
            "{} \"{}\" ({:.0}, {:.0})",
            item.kind, item.name, item.point.x, item.point.y
        ),
    }
}

/// Cherche un élément de l'application au premier plan par son libellé, sans tenir compte
/// de la casse ni des accents. Une erreur claire dit si rien ne correspond ou si plusieurs
/// éléments correspondent.
pub fn find(label: &str, kind: Option<&str>) -> Outcome<Found> {
    let query = fold(label.trim());
    if query.is_empty() {
        return Err("Give the name of an element. See: fsplus elements".into());
    }
    let (pid, app_name, tree) = scan()?;
    let title = window_title(pid, &app_name);
    let wanted = kind.map(str::to_lowercase);
    let pool: Vec<&Found> = tree
        .elements
        .iter()
        .filter(|e| wanted.as_deref().is_none_or(|k| e.kind == k))
        .filter(|e| !fold(&e.name).trim().is_empty())
        .collect();
    let tiers: [fn(&str, &str) -> bool; 3] = [
        |name, query| name == query,
        |name, query| name.starts_with(query),
        |name, query| name.contains(query),
    ];
    for test in tiers {
        let hits: Vec<&Found> = pool
            .iter()
            .copied()
            .filter(|e| test(fold(&e.name).trim(), &query))
            .collect();
        match hits.len() {
            0 => continue,
            1 => {
                let found = hits[0];
                if !found.enabled {
                    return Err(format!(
                        "The {} \"{}\" is disabled.",
                        found.kind, found.name
                    ));
                }
                let mut found = found.clone();
                found.window = title;
                return Ok(found);
            }
            _ => return Err(several(label, &hits)),
        }
    }
    Err(none(label, wanted.as_deref(), &pool, &title))
}

fn several(label: &str, hits: &[&Found]) -> String {
    let mut list: Vec<String> = hits
        .iter()
        .take(8)
        .map(|e| format!("{}{}", short(e, None), disabled(e)))
        .collect();
    if hits.len() > 8 {
        list.push(format!("… and {} more", hits.len() - 8));
    }
    format!(
        "Several elements match \"{label}\": {}. Use a longer name, or click by position with fsplus elements and click x y.",
        list.join(", ")
    )
}

fn none(label: &str, kind: Option<&str>, pool: &[&Found], title: &str) -> String {
    let what = match kind {
        Some(k) => format!("No {k}"),
        None => "No element".to_string(),
    };
    if pool.is_empty() {
        return format!(
            "{what} is readable in the active window \"{title}\": use the screenshot."
        );
    }
    let mut names: Vec<String> = pool
        .iter()
        .take(8)
        .map(|e| format!("{}{}", short(e, None), disabled(e)))
        .collect();
    if pool.len() > 8 {
        names.push(format!("… and {} more", pool.len() - 8));
    }
    format!(
        "{what} matches \"{label}\" in the active window. Readable: {}. See: fsplus elements.",
        names.join(", ")
    )
}

/// Un libellé lisible de l'application au premier plan contient-il ce texte ? Pour `waitfor`.
pub fn appears(label: &str) -> Option<String> {
    let needle = fold(label.trim());
    if needle.is_empty() {
        return None;
    }
    let (_, _, tree) = scan().ok()?;
    tree.elements
        .into_iter()
        .find(|e| fold(&e.name).contains(&needle))
        .map(|e| format!("{} \"{}\"", e.kind, e.name))
        .or_else(|| {
            tree.texts
                .into_iter()
                .find(|t| fold(t).contains(&needle))
                .map(|t| format!("text \"{}\"", t.chars().take(80).collect::<String>()))
        })
}

/// Texte visible de l'application au premier plan, pour `fsplus read`.
pub fn text() -> Outcome<String> {
    let (pid, app_name, tree) = scan()?;
    let title = window_title(pid, &app_name);
    let joined = tree.texts.join("\n").trim().to_string();
    if joined.is_empty() {
        return Ok(format!(
            "Window: {title}\nNothing readable in this window: use the screenshot."
        ));
    }
    let chars: Vec<char> = joined.chars().collect();
    let body = if chars.len() > TEXT_MAX {
        format!(
            "{}\n[text cut at {TEXT_MAX} characters]",
            chars[..TEXT_MAX].iter().collect::<String>()
        )
    } else {
        joined
    };
    Ok(format!("Window: {title}\n{body}"))
}

/// Met au premier plan la fenêtre de l'application `pid` dont le titre contient ce texte.
pub fn raise_and_focus(pid: i32, title: &str) -> bool {
    let Some(api) = ax() else {
        return false;
    };
    let Some(cf) = cf() else {
        return false;
    };
    unsafe {
        let app = (api.create_app)(pid);
        if app.is_null() {
            return false;
        }
        let mut raised = false;
        if let Some(windows) = copy(app, "AXWindows") {
            let wanted = fold(title.trim());
            let count = cf.array_count(windows);
            for i in 0..count {
                let window = cf.array_get(windows, i) as AxElement;
                if window.is_null() {
                    continue;
                }
                let name = string_attr(window, "AXTitle").unwrap_or_default();
                let hit = wanted.is_empty()
                    || fold(&name).contains(&wanted)
                    || fold(title.trim()).contains(&fold(&name));
                if hit && !name.is_empty() {
                    let raise = cf.string("AXRaise");
                    let _ = (api.perform)(window, raise);
                    cf.release(raise);
                    let main_key = cf.string("AXMain");
                    let _ = (api.set_attr)(window, main_key, cf.boolean_true);
                    cf.release(main_key);
                    let focused = cf.string("AXFocusedWindow");
                    let _ = (api.set_attr)(app, focused, window);
                    cf.release(focused);
                    raised = true;
                    break;
                }
            }
            cf.release(windows);
        }
        cf.release(app);
        raised
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_fold() {
        assert_eq!(fold("Enregistrer"), "enregistrer");
        assert_eq!(fold("Terminé — Écran"), "termine — ecran");
        assert_eq!(fold("Cœur"), "coeur");
    }
}
