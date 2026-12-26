//! Boutons, champs et liens de la fenêtre active, tels que Windows les décrit aux lecteurs d'écran.
//! Leur position exacte évite à l'IA de viser à l'œil, et beaucoup s'activent sans la souris.

use super::{allowed, desk, input, Outcome};
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const MAX: usize = 150;
/// Longueur maximale du texte renvoyé par `read`.
const TEXT_MAX: usize = 8_000;
const KINDS: [(UIA_CONTROLTYPE_ID, &str); 14] = [
    (UIA_ButtonControlTypeId, "button"),
    (UIA_SplitButtonControlTypeId, "button"),
    (UIA_EditControlTypeId, "field"),
    (UIA_DocumentControlTypeId, "document"),
    (UIA_HyperlinkControlTypeId, "link"),
    (UIA_CheckBoxControlTypeId, "checkbox"),
    (UIA_RadioButtonControlTypeId, "radio"),
    (UIA_ComboBoxControlTypeId, "list"),
    (UIA_MenuItemControlTypeId, "menu"),
    (UIA_TabItemControlTypeId, "tab"),
    (UIA_ListItemControlTypeId, "item"),
    (UIA_TreeItemControlTypeId, "item"),
    (UIA_DataItemControlTypeId, "item"),
    (UIA_SliderControlTypeId, "slider"),
];

/// Un bouton, champ ou lien lisible de la fenêtre active.
#[derive(Clone)]
pub struct Found {
    pub kind: &'static str,
    pub name: String,
    pub point: POINT,
    pub enabled: bool,
    /// Fenêtre où il a été trouvé, et l'élément lui-même pour agir sans la souris.
    window: HWND,
    element: IUIAutomationElement,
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

/// Éléments de la fenêtre active. Leurs positions sont celles de l'écran entier, qui devient
/// le repère des coordonnées suivantes.
pub fn list() -> Outcome<String> {
    let window = unsafe { GetForegroundWindow() };
    let found =
        unsafe { collect(window) }.map_err(|e| format!("This window cannot be read ({e})."))?;
    let before = desk::view().ok();
    let view = desk::aim(None)?;
    let mut title = format!("Window: {}", desk::title(window));
    if before.is_some_and(|old| old != view) {
        let (w, h) = view.image();
        title.push_str(&format!(
     "\nCoordinates now refer to the whole screen ({w}x{h}), no longer to the previous screenshot."
        ));
    }
    let mut lines = vec![title];
    for item in &found {
        let Some(at) = view.inside(item.point) else {
            continue;
        };
        if lines.len() > MAX {
            lines.push("… more elements not listed".into());
            break;
        }
        lines.push(format!(
            "{}{}",
            short(item.kind, &item.name, Some(at)),
            disabled(item)
        ));
    }
    if lines.len() == 1 {
        lines.push("Nothing readable in this window: use the screenshot.".into());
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

fn short(kind: &str, name: &str, at: Option<(i32, i32)>) -> String {
    match at {
        Some((x, y)) => format!("{kind} \"{name}\" ({x}, {y})"),
        None => format!("{kind} \"{name}\""),
    }
}

/// Élément cité dans une erreur. Sa position est celle de la capture d'écran jointe à l'échec ;
/// elle est omise s'il n'y est pas.
fn cited(item: &Found) -> String {
    let at = desk::look(None).ok().and_then(|v| v.inside(item.point));
    format!("{}{}", short(item.kind, &item.name, at), disabled(item))
}

/// Cherche un élément de la fenêtre active par son libellé, sans tenir compte de la casse
/// ni des accents. Une erreur claire dit si rien ne correspond ou si plusieurs éléments
/// correspondent.
pub fn find(label: &str, kind: Option<&str>) -> Outcome<Found> {
    find_in(unsafe { GetForegroundWindow() }, label, kind)
}

fn find_in(window: HWND, label: &str, kind: Option<&str>) -> Outcome<Found> {
    let query = fold(label.trim());
    if query.is_empty() {
        return Err("Give the name of an element. See: fsplus elements".into());
    }
    let all =
        unsafe { collect(window) }.map_err(|e| format!("This window cannot be read ({e})."))?;
    let wanted = kind.map(str::to_lowercase);
    let pool: Vec<&Found> = all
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
                return Ok(found.clone());
            }
            _ => return Err(several(label, &hits)),
        }
    }
    Err(none(label, wanted.as_deref(), &pool, &desk::title(window)))
}

fn several(label: &str, hits: &[&Found]) -> String {
    let mut list: Vec<String> = hits.iter().take(8).map(|e| cited(e)).collect();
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
        return format!("{what} is readable in the active window \"{title}\": use the screenshot.");
    }
    let mut names: Vec<String> = pool.iter().take(8).map(|e| cited(e)).collect();
    if pool.len() > 8 {
        names.push(format!("… and {} more", pool.len() - 8));
    }
    format!(
        "{what} matches \"{label}\" in the active window. Readable: {}. See: fsplus elements.",
        names.join(", ")
    )
}

/// Active un élément sans bouger la souris. `false` : rien n'a été fait, il faut cliquer.
/// Après un échec en cours d'action, pas de clic de secours : l'action pourrait être faite deux fois.
pub fn press(item: &Found) -> Outcome<bool> {
    allowed()?;
    input::check(item.window)?;
    let result = match item.kind {
        "button" | "link" | "menu" | "checkbox" => unsafe { trigger(&item.element) },
        // Sélectionner deux fois est sans effet : un clic peut suivre un échec.
        "radio" | "tab" => return Ok(unsafe { select(&item.element) }.unwrap_or(false)),
        _ => return Ok(false),
    };
    match result {
 Ok(done) => Ok(done),
        Err(e) if e.code().0 as u32 == UIA_E_NOTSUPPORTED => Ok(false),
 // Un bouton qui ouvre une boîte de dialogue peut ne répondre qu'à sa fermeture.
        Err(e) if e.code().0 as u32 == UIA_E_TIMEOUT => Ok(true),
        Err(e) => Err(format!(
     "The {} \"{}\" did not confirm the action ({e}). It may have worked: check the screenshot before trying again.",
     item.kind, item.name
        )),
    }
}

unsafe fn trigger(element: &IUIAutomationElement) -> Result<bool> {
    if let Ok(pattern) =
        element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
    {
        return pattern.Invoke().map(|_| true);
    }
    if let Ok(pattern) =
        element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
    {
        return pattern.Toggle().map(|_| true);
    }
    let Ok(pattern) = element
        .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
    else {
        return Ok(false);
    };
    let state = pattern.CurrentExpandCollapseState()?;
    if state == ExpandCollapseState_LeafNode {
        return Ok(false);
    }
    if state == ExpandCollapseState_Expanded {
        pattern.Collapse()?;
    } else {
        pattern.Expand()?;
    }
    Ok(true)
}

/// Sélection vérifiée : certaines applications l'acceptent sans rien faire.
unsafe fn select(element: &IUIAutomationElement) -> Result<bool> {
    let pattern: IUIAutomationSelectionItemPattern =
        element.GetCurrentPatternAs(UIA_SelectionItemPatternId)?;
    pattern.Select()?;
    Ok(pattern.CurrentIsSelected()?.as_bool())
}

/// Place le curseur d'écriture dans un champ vide sans la souris. `false` : il faut cliquer.
/// Un champ déjà rempli reste cliqué, pour écrire au même endroit qu'une personne.
pub fn enter(item: &Found) -> Outcome<bool> {
    allowed()?;
    input::check(item.window)?;
    if !unsafe { empty(&item.element) }.unwrap_or(false)
        || unsafe { item.element.SetFocus() }.is_err()
    {
        return Ok(false);
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    Ok(unsafe { item.element.CurrentHasKeyboardFocus() }.is_ok_and(|f| f.as_bool()))
}

unsafe fn empty(element: &IUIAutomationElement) -> Result<bool> {
    if element.CurrentIsPassword()?.as_bool() {
        return Ok(false);
    }
    let pattern: IUIAutomationValuePattern = element.GetCurrentPatternAs(UIA_ValuePatternId)?;
    Ok(pattern.CurrentValue()?.is_empty())
}

/// Un texte de la fenêtre active contient-il celui-ci ? Pour `waitfor`.
/// Les simples textes comptent aussi, comme un message « Enregistré ».
pub fn appears(label: &str) -> Option<String> {
    let needle = fold(label.trim());
    if needle.is_empty() {
        return None;
    }
    unsafe { appears_in(GetForegroundWindow(), &needle) }.ok()?
}

unsafe fn appears_in(window: HWND, needle: &str) -> Result<Option<String>> {
    let service = service()?;
    let root = service.ElementFromHandle(window)?;
    let all = shown(
        &service,
        &root,
        &[UIA_NamePropertyId, UIA_ControlTypePropertyId],
    )?;
    for i in 0..all.Length()? {
        let Ok(element) = all.GetElement(i) else {
            continue;
        };
        let name = element.CachedName().map(|n| n.to_string());
        let name = name.unwrap_or_default();
        if !fold(&name).contains(needle) {
            continue;
        }
        let id = element.CachedControlType().unwrap_or_default();
        let kind = KINDS.iter().find(|(k, _)| *k == id);
        let kind = kind.map_or("text", |(_, kind)| kind);
        let name: String = name.trim().chars().take(80).collect();
        return Ok(Some(short(kind, &name, None)));
    }
    Ok(None)
}

/// Texte visible de la fenêtre active, pour `fsplus read`.
pub fn text() -> Outcome<String> {
    let window = unsafe { GetForegroundWindow() };
    let title = desk::title(window);
    let parts =
        unsafe { texts(window) }.map_err(|e| format!("This window cannot be read ({e})."))?;
    let joined = parts.join("\n").trim().to_string();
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

unsafe fn service() -> Result<IUIAutomation> {
    let service: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL)?;
    if let Ok(service) = service.cast::<IUIAutomation2>() {
        // Une application bloquée ne doit pas bloquer l'IA.
        let _ = service.SetTransactionTimeout(8_000);
    }
    Ok(service)
}

/// Éléments affichés sous celui-ci, avec ces propriétés déjà lues.
unsafe fn shown(
    service: &IUIAutomation,
    root: &IUIAutomationElement,
    properties: &[UIA_PROPERTY_ID],
) -> Result<IUIAutomationElementArray> {
    let cache = service.CreateCacheRequest()?;
    for property in properties {
        cache.AddProperty(*property)?;
    }
    let visible =
        service.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?;
    root.FindAllBuildCache(TreeScope_Descendants, &visible, &cache)
}

unsafe fn collect(window: HWND) -> Result<Vec<Found>> {
    let service = service()?;
    let root = service.ElementFromHandle(window)?;
    let all = shown(
        &service,
        &root,
        &[
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsEnabledPropertyId,
        ],
    )?;
    let mut found = Vec::new();
    for i in 0..all.Length()? {
        // Un élément peut disparaître pendant la lecture.
        if let Ok(Some(item)) = describe(window, &all.GetElement(i)?) {
            found.push(item);
        }
    }
    Ok(found)
}

unsafe fn describe(window: HWND, element: &IUIAutomationElement) -> Result<Option<Found>> {
    let kind = element.CachedControlType()?;
    let Some((_, kind)) = KINDS.iter().find(|(k, _)| *k == kind) else {
        return Ok(None);
    };
    let name = element.CachedName().map(|n| n.to_string());
    let name: String = name.unwrap_or_default().chars().take(80).collect();
    let r = element.CachedBoundingRectangle()?;
    if r.right <= r.left || r.bottom <= r.top || (name.trim().is_empty() && *kind != "field") {
        return Ok(None);
    }
    Ok(Some(Found {
        kind,
        name: name.trim().to_string(),
        point: POINT {
            x: (r.left + r.right) / 2,
            y: (r.top + r.bottom) / 2,
        },
        enabled: element.CachedIsEnabled()?.as_bool(),
        window,
        element: element.clone(),
    }))
}

/// Texte porté par la fenêtre elle-même (documents, pages web).
unsafe fn texts(window: HWND) -> Result<Vec<String>> {
    let service = service()?;
    let root = service.ElementFromHandle(window)?;
    let mut parts: Vec<String> = Vec::new();
    if let Some(found) = pattern_text(&root) {
        let found = found.trim().to_string();
        if !found.is_empty() {
            parts.push(found);
        }
    }
    if parts.is_empty() {
        // Documents et champs de la fenêtre : leur texte est porté par chaque contrôle.
        let all = shown(
            &service,
            &root,
            &[UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId],
        )?;
        for i in 0..all.Length()? {
            let Ok(element) = all.GetElement(i) else {
                continue;
            };
            let Ok(kind) = element.CachedControlType() else {
                continue;
            };
            if kind != UIA_DocumentControlTypeId && kind != UIA_EditControlTypeId {
                continue;
            }
            // Mot de passe, ou impossible de savoir : le contenu n'est pas lu.
            if !element.CachedIsPassword().is_ok_and(|p| !p.as_bool()) {
                continue;
            }
            let text = pattern_text(&element).or_else(|| value_text(&element));
            if let Some(found) = text {
                let found = found.trim().to_string();
                if !found.is_empty() && !parts.contains(&found) {
                    parts.push(found);
                }
            }
            if parts.len() >= 40 {
                break;
            }
        }
    }
    Ok(parts)
}

unsafe fn pattern_text(element: &IUIAutomationElement) -> Option<String> {
    let pattern: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
    let range = pattern.DocumentRange().ok()?;
    let value = range.GetText(-1).ok()?.to_string();
    (!value.trim().is_empty()).then_some(value)
}

unsafe fn value_text(element: &IUIAutomationElement) -> Option<String> {
    let pattern: IUIAutomationValuePattern =
        element.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
    let value = pattern.CurrentValue().ok()?.to_string();
    (!value.trim().is_empty()).then_some(value)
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

    #[test]
    fn positions_only_when_known() {
        assert_eq!(short("button", "OK", Some((3, 4))), "button \"OK\" (3, 4)");
        assert_eq!(short("button", "OK", None), "button \"OK\"");
    }

    /// Vraie petite fenêtre, sans souris ni clavier. Elle s'affiche un instant :
    /// `cargo test --manifest-path loader/Cargo.toml real_window -- --ignored`.
    #[test]
    #[ignore = "affiche une fenêtre"]
    fn real_window() {
        use windows::core::{w, PCWSTR};
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        use windows::Win32::UI::WindowsAndMessaging::*;

        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let make = |class: PCWSTR, text: PCWSTR, style: u32, y: i32, parent: Option<HWND>| {
                let style = WINDOW_STYLE(style) | WS_VISIBLE;
                let (w, h) = if parent.is_some() {
                    (200, 25)
                } else {
                    (320, 240)
                };
                CreateWindowExW(
                    WS_EX_NOACTIVATE,
                    class,
                    text,
                    style,
                    20,
                    y,
                    w,
                    h,
                    parent,
                    None,
                    None,
                    None,
                )
                .unwrap()
            };
            let top = make(w!("#32770"), w!("FS Plus essai"), WS_CAPTION.0, 20, None);
            let child = WS_CHILD.0;
            let check = child | BS_AUTOCHECKBOX as u32;
            let boxed = make(w!("BUTTON"), w!("Option essai"), check, 10, Some(top));
            make(w!("STATIC"), w!("Enregistré"), child, 40, Some(top));
            make(w!("EDIT"), w!("texte visible"), child, 70, Some(top));
            let hidden = child | ES_PASSWORD as u32;
            make(w!("EDIT"), w!("secret"), hidden, 100, Some(top));
            tell.send((top.0 as isize, boxed.0 as isize)).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&message);
            }
        });
        let (top, boxed) = told.recv().unwrap();
        let (top, boxed) = (HWND(top as *mut _), HWND(boxed as *mut _));
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let checked = || SendMessageW(boxed, BM_GETCHECK, None, None).0;

            let item = find_in(top, "option essai", Some("checkbox")).unwrap();
            // Contrôle éteint : rien ne doit se passer.
            assert!(press(&item).is_err());
            assert_eq!(checked(), 0);
            *super::super::STATUS.lock().unwrap() = "ready";
            let pressed = press(&item);
            *super::super::STATUS.lock().unwrap() = "off";
            assert_eq!(pressed, Ok(true));
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert_eq!(checked(), 1);

            assert!(appears_in(top, "enregistre").unwrap().is_some());
            assert!(appears_in(top, "introuvable").unwrap().is_none());

            let read = texts(top).unwrap().join("\n");
            assert!(read.contains("texte visible"), "{read}");
            assert!(!read.contains("secret"), "{read}");
        }
    }
}
