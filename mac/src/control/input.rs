//! Ce que l'IA fait sur macOS : souris et clavier, à vitesse visible.
//! Aucun envoi vers un terminal ni dans l'application France Student elle-même.

use super::ffi::{self, cf, function, CGPoint};
use super::{allowed, desk, elements, keys, Outcome};
use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;
use std::time::Duration;

const STEP: Duration = Duration::from_millis(8);
const ACCESSIBILITY: &str = "Accessibility permission is missing for FS Plus. Enable it in \
    System Settings > Privacy & Security > Accessibility, then try again.";

const TERMINAL_NAMES: [&str; 10] = [
    "terminal",
    "iterm",
    "iterm2",
    "wezterm",
    "alacritty",
    "kitty",
    "hyper",
    "warp",
    "ghostty",
    "console",
];
const TERMINAL_BUNDLES: [&str; 9] = [
    "com.apple.terminal",
    "com.googlecode.iterm2",
    "com.github.wez.wezterm",
    "org.alacritty",
    "net.kovidgoyal.kitty",
    "com.hyper.hyper",
    "dev.warp.warp",
    "com.mitchellh.ghostty",
    "com.apple.console",
];

type EventCreateFn = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type EventLocationFn = unsafe extern "C" fn(*mut c_void) -> CGPoint;
type EventPostFn = unsafe extern "C" fn(u32, *mut c_void);
type CreateMouseFn = unsafe extern "C" fn(*mut c_void, u32, CGPoint, u32) -> *mut c_void;
type CreateKeyFn = unsafe extern "C" fn(*mut c_void, u16, u8) -> *mut c_void;
type SetUnicodeFn = unsafe extern "C" fn(*mut c_void, usize, *const u16);
type SetFlagsFn = unsafe extern "C" fn(*mut c_void, u64);
type ScrollFn = unsafe extern "C" fn(*mut c_void, u32, u32, i32, i32, i32) -> *mut c_void;

struct Input {
    event_create: EventCreateFn,
    event_location: EventLocationFn,
    post: EventPostFn,
    mouse_create: CreateMouseFn,
    key_create: CreateKeyFn,
    set_unicode: SetUnicodeFn,
    set_flags: SetFlagsFn,
    scroll_create: ScrollFn,
}

static INPUT: OnceLock<Option<Input>> = OnceLock::new();

fn api() -> Option<&'static Input> {
    INPUT
        .get_or_init(|| unsafe {
            Some(Input {
                event_create: function("CGEventCreate")?,
                event_location: function("CGEventGetLocation")?,
                post: function("CGEventPost")?,
                mouse_create: function("CGEventCreateMouseEvent")?,
                key_create: function("CGEventCreateKeyboardEvent")?,
                set_unicode: function("CGEventKeyboardSetUnicodeString")?,
                set_flags: function("CGEventSetFlags")?,
                scroll_create: function("CGEventCreateScrollWheelEvent2")?,
            })
        })
        .as_ref()
}

const TAP: u32 = 0; // kCGHIDEventTap
const LEFT_DOWN: u32 = 1;
const LEFT_UP: u32 = 2;
const RIGHT_DOWN: u32 = 3;
const RIGHT_UP: u32 = 4;
const MOUSE_MOVED: u32 = 5;
const LEFT_DRAG: u32 = 6;
const OTHER_DOWN: u32 = 25;
const OTHER_UP: u32 = 26;
const BUTTON_LEFT: u32 = 0;
const BUTTON_RIGHT: u32 = 1;
const BUTTON_CENTER: u32 = 2;

// --- Application au premier plan ---------------------------------------------------------

/// pid, nom et identifiant du paquet de l'application au premier plan.
pub fn frontmost_app() -> (i32, String, String) {
    unsafe {
        let o = crate::objc::objc();
        let workspace = o.id0(o.class("NSWorkspace"), "sharedWorkspace");
        if workspace.is_null() {
            return (0, String::new(), String::new());
        }
        let app = o.id0(workspace, "frontmostApplication");
        if app.is_null() {
            return (0, String::new(), String::new());
        }
        let pid = ffi::msg_i64(app, "processIdentifier") as i32;
        let name = ffi::objc_text(o.id0(app, "localizedName")).unwrap_or_default();
        let bundle = ffi::objc_text(o.id0(app, "bundleIdentifier")).unwrap_or_default();
        (pid, name, bundle)
    }
}

pub fn frontmost_pid() -> i32 {
    frontmost_app().0
}

const APP_SELF: &str = "This is the France Student app itself, which you must not control. \
    Do not click or type in it.";
const TERMINAL_OFF: &str = "Terminals are off limits for these tools. Do it another way, \
    or give the user the command to run themselves.";

fn is_terminal(name: &str, bundle: &str) -> bool {
    let name = name.to_lowercase();
    let bundle = bundle.to_lowercase();
    TERMINAL_NAMES.iter().any(|t| name == *t)
        || TERMINAL_BUNDLES.iter().any(|t| bundle == *t)
        || bundle.contains("terminal")
        || bundle.contains("iterm")
}

/// Refuse les terminaux et l'application elle-même pour la fenêtre au premier plan (clavier).
fn guard() -> Outcome<()> {
    if !elements::trusted() {
        return Err(ACCESSIBILITY.into());
    }
    let (pid, name, bundle) = frontmost_app();
    if pid == std::process::id() as i32 {
        return Err(APP_SELF.into());
    }
    if is_terminal(&name, &bundle) {
        return Err(TERMINAL_OFF.into());
    }
    Ok(())
}

fn active() -> Outcome<()> {
    allowed()?;
    guard()
}

/// Refuse une fenêtre sous le point visé : l'application elle-même ou un terminal.
fn guard_window(win: Option<&desk::WinInfo>) -> Outcome<()> {
    if !elements::trusted() {
        return Err(ACCESSIBILITY.into());
    }
    let Some(win) = win else {
        return Ok(());
    };
    if win.pid == std::process::id() as i32 {
        return Err(APP_SELF.into());
    }
    if is_terminal(&win.owner, "") {
        return Err(TERMINAL_OFF.into());
    }
    Ok(())
}

/// Souris : vérifie la fenêtre sous le point, comme sous Windows.
fn guard_at(point: CGPoint) -> Outcome<()> {
    allowed()?;
    guard_window(desk::window_at(point).as_ref())
}

// --- Souris ------------------------------------------------------------------------------

fn release(event: *mut c_void) {
    if let Some(cf) = cf() {
        unsafe {
            cf.release(event);
        }
    }
}

fn mouse_post(api: &Input, kind: u32, at: CGPoint, button: u32) {
    unsafe {
        let event = (api.mouse_create)(ptr::null_mut(), kind, at, button);
        if event.is_null() {
            return;
        }
        (api.post)(TAP, event);
        release(event);
    }
}

/// Position actuelle de la souris.
pub fn location() -> Option<CGPoint> {
    unsafe {
        let api = api()?;
        let event = (api.event_create)(ptr::null_mut());
        if event.is_null() {
            return None;
        }
        let at = (api.event_location)(event);
        release(event);
        Some(at)
    }
}

/// Amène la souris au point voulu, assez lentement pour être suivie des yeux.
pub fn glide(to: CGPoint) -> Outcome<()> {
    let api = api().ok_or("Input is unavailable on this Mac.")?;
    let from = location().ok_or_else(|| "The mouse is not available.".to_string())?;
    let distance = (to.x - from.x).hypot(to.y - from.y);
    let steps = (distance / 22.0).clamp(1.0, 45.0) as i32;
    for i in 1..=steps {
        allowed()?;
        let t = i as f64 / steps as f64;
        let t = t * t * (3.0 - 2.0 * t);
        let at = CGPoint {
            x: from.x + (to.x - from.x) * t,
            y: from.y + (to.y - from.y) * t,
        };
        mouse_post(api, MOUSE_MOVED, at, BUTTON_LEFT);
        std::thread::sleep(STEP);
    }
    Ok(())
}

pub fn click(point: CGPoint, button: &str, count: i32) -> Outcome<()> {
    let (down, up, id) = match button {
        "left" => (LEFT_DOWN, LEFT_UP, BUTTON_LEFT),
        "right" => (RIGHT_DOWN, RIGHT_UP, BUTTON_RIGHT),
        "middle" => (OTHER_DOWN, OTHER_UP, BUTTON_CENTER),
        _ => return Err("button must be left, right or middle.".into()),
    };
    guard_at(point)?;
    glide(point)?;
    // Ce qui est sous la souris a pu changer pendant le trajet.
    guard_at(point)?;
    let api = api().ok_or("Input is unavailable on this Mac.")?;
    std::thread::sleep(Duration::from_millis(20));
    for _ in 0..count.clamp(1, 3) {
        mouse_post(api, down, point, id);
        std::thread::sleep(Duration::from_millis(40));
        mouse_post(api, up, point, id);
        std::thread::sleep(Duration::from_millis(60));
    }
    Ok(())
}

/// Bouton gauche enfoncé le long du chemin. Il est toujours relâché.
pub fn drag(path: &[CGPoint]) -> Outcome<()> {
    if path.len() < 2 {
        return Err("path needs at least two points.".into());
    }
    let first = path[0];
    guard_at(first)?;
    let api = api().ok_or("Input is unavailable on this Mac.")?;
    glide(first)?;
    std::thread::sleep(Duration::from_millis(60));
    mouse_post(api, LEFT_DOWN, first, BUTTON_LEFT);
    std::thread::sleep(Duration::from_millis(60));
    let mut current = first;
    let mut moved: Outcome<()> = Ok(());
    for &to in &path[1..] {
        let distance = (to.x - current.x).hypot(to.y - current.y);
        let steps = (distance / 22.0).clamp(1.0, 45.0) as i32;
        for i in 1..=steps {
            if let Err(e) = allowed() {
                moved = Err(e);
                break;
            }
            let t = i as f64 / steps as f64;
            let t = t * t * (3.0 - 2.0 * t);
            let at = CGPoint {
                x: current.x + (to.x - current.x) * t,
                y: current.y + (to.y - current.y) * t,
            };
            mouse_post(api, LEFT_DRAG, at, BUTTON_LEFT);
            std::thread::sleep(STEP);
        }
        if moved.is_err() {
            break;
        }
        current = to;
    }
    std::thread::sleep(Duration::from_millis(60));
    mouse_post(api, LEFT_UP, current, BUTTON_LEFT);
    moved
}

pub fn scroll(point: CGPoint, direction: &str, amount: i32) -> Outcome<()> {
    let (vertical, horizontal) = match direction {
        "up" => (3, 0),
        "down" => (-3, 0),
        "right" => (0, -3),
        "left" => (0, 3),
        _ => return Err("direction must be up, down, left or right.".into()),
    };
    guard_at(point)?;
    glide(point)?;
    guard_at(point)?;
    let api = api().ok_or("Input is unavailable on this Mac.")?;
    for _ in 0..amount.clamp(1, 30) {
        allowed()?;
        unsafe {
            let event = (api.scroll_create)(
                ptr::null_mut(),
                1, // kCGScrollEventUnitLine
                2,
                vertical,
                horizontal,
                0,
            );
            if event.is_null() {
                return Err("macOS refused the scroll.".into());
            }
            (api.post)(TAP, event);
            release(event);
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Ok(())
}

// --- Clavier -----------------------------------------------------------------------------

fn tap_key(api: &Input, code: u16, flags: u64) {
    unsafe {
        for down in [true, false] {
            let event = (api.key_create)(ptr::null_mut(), code, down as u8);
            if event.is_null() {
                continue;
            }
            if flags != 0 {
                (api.set_flags)(event, flags);
            }
            (api.post)(TAP, event);
            release(event);
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}

fn type_char(api: &Input, c: char) {
    let mut units = [0u16; 2];
    for unit in c.encode_utf16(&mut units) {
        unsafe {
            for down in [true, false] {
                let event = (api.key_create)(ptr::null_mut(), 0, down as u8);
                if event.is_null() {
                    continue;
                }
                (api.set_unicode)(event, 1, unit as *const u16);
                (api.post)(TAP, event);
                release(event);
            }
        }
    }
}

pub fn write(text: &str) -> Outcome<()> {
    active()?;
    let api = api().ok_or("Input is unavailable on this Mac.")?;
    if text.chars().count() > 5000 {
        return Err("Type at most 5000 characters at a time.".into());
    }
    let pid = frontmost_pid();
    for (i, c) in text.replace("\r\n", "\n").chars().enumerate() {
        allowed()?;
        if frontmost_pid() != pid {
            return Err(format!(
                "Another window came to the front after {i} characters, so typing stopped."
            ));
        }
        match c {
            '\n' => tap_key(api, 36, 0),
            '\t' => tap_key(api, 48, 0),
            c if c.is_control() => continue,
            c => type_char(api, c),
        }
        std::thread::sleep(STEP);
    }
    Ok(())
}

pub fn press(combination: &str, times: i32) -> Outcome<()> {
    let (flags, code) = keys::combination(combination)?;
    let api = api().ok_or("Input is unavailable on this Mac.")?;
    // Raccourcis du système (changement d'application, fermeture, Finder…) : ils ne visent
    // pas la fenêtre active.
    let system = flags & keys::CMD != 0 && [48, 49, 12, 4, 46].contains(&code);
    for _ in 0..times.clamp(1, 50) {
        if system {
            allowed()?;
        } else {
            active()?;
        }
        if code == keys::ESCAPE {
            super::own_escape();
        }
        tap_key(api, code, flags);
        std::thread::sleep(Duration::from_millis(30));
    }
    Ok(())
}

/// Met au premier plan la fenêtre dont le titre contient ce texte.
pub fn focus(title: &str) -> Outcome<String> {
    allowed()?;
    let wanted = title.trim().to_lowercase();
    let list = desk::windows();
    let found = list
        .iter()
        .filter(|w| w.pid != std::process::id() as i32)
        .find(|w| !wanted.is_empty() && w.title.to_lowercase().contains(&wanted));
    let Some(win) = found else {
        let titles: Vec<&str> = list.iter().map(|w| w.title.as_str()).collect();
        return Err(format!("No such window. Open: {}", titles.join(" | ")));
    };
    let pid = win.pid;
    unsafe {
        let o = crate::objc::objc();
        let cls = o.class("NSRunningApplication");
        let app = o.id1(
            cls,
            "runningApplicationWithProcessIdentifier:",
            pid as usize as *mut c_void,
        );
        if app.is_null() {
            return Err("macOS could not find this app.".into());
        }
        // NSApplicationActivateIgnoringOtherApps = 1 << 1.
        o.void1(app, "activateWithOptions:", 2usize as *mut c_void);
        elements::raise_and_focus(pid, &win.title);
    }
    for _ in 0..8 {
        if frontmost_pid() == pid {
            std::thread::sleep(Duration::from_millis(100));
            return Ok(win.title.clone());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("macOS kept another window in front. Click its Dock icon.".into())
}
