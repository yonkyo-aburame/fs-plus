//! Ce que l'IA fait : souris et clavier, à vitesse visible.
//! Aucun envoi vers un terminal, la fenêtre Exécuter ou l'application France Student elle-même.

use super::{allowed, desk, ring, Outcome};
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const STEP: Duration = Duration::from_millis(8);
/// Attente après chaque caractère, en millisecondes (lente, normale, rapide). Pas moins de 20 :
/// envoyés plus vite, des caractères peuvent être perdus ou répétés par l'application.
const LETTER: [u64; 3] = [35, 25, 20];
/// Maintien minimal d'une touche entre l'appui et le relâchement, en millisecondes.
/// Envoyer les deux dans le même appel SendInput peut perdre ou répéter des lettres.
const HOLD: Duration = Duration::from_millis(5);
/// Pause après un retour à la ligne ou une tabulation, le temps que l'éditeur suive.
const NEWLINE: Duration = Duration::from_millis(80);
const TAB: Duration = Duration::from_millis(40);
const TERMINALS: [&str; 12] = [
    "windowsterminal",
    "openconsole",
    "conhost",
    "cmd",
    "powershell",
    "powershell_ise",
    "pwsh",
    "wezterm-gui",
    "alacritty",
    "mintty",
    "wsl",
    "regedit",
];

/// Fenêtres où l'IA n'écrit ni ne clique.
pub fn check(window: HWND) -> Outcome<()> {
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if root == crate::window::handle() {
        return Err(
            "This is the France Student app itself, which you must not control. \
      Open or focus the window you need with fsplus open or fsplus focus."
                .into(),
        );
    }
    let class = desk::class(root);
    let program = desk::program(root);
    let console = ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS"].contains(&class.as_str());
    let run = class == "#32770"
        && program == "explorer"
        && unsafe { FindWindowExW(Some(root), None, w!("ComboBox"), None) }.is_ok();
    if console || run || TERMINALS.contains(&program.as_str()) {
        return Err(
            "Terminals, the registry editor and the Run box are off limits for these \
      tools. Do it another way, or give the user the command to run themselves."
                .into(),
        );
    }
    Ok(())
}

fn active() -> Outcome<()> {
    allowed()?;
    check(unsafe { GetForegroundWindow() })
}

fn send(inputs: &[INPUT]) -> Outcome<()> {
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Windows refused the input. An administrator prompt or the lock screen may be open: ask the user.".into())
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, x: i32, y: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x,
                dy: y,
                mouseData: data as u32,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn place(p: POINT) -> Outcome<()> {
    let size = |n| unsafe { GetSystemMetrics(n) }.max(1) as i64;
    let start = |n| unsafe { GetSystemMetrics(n) } as i64;
    let (w, h) = (size(SM_CXVIRTUALSCREEN), size(SM_CYVIRTUALSCREEN));
    let x = ((p.x as i64 - start(SM_XVIRTUALSCREEN)) * 65536 + w - 1) / w;
    let y = ((p.y as i64 - start(SM_YVIRTUALSCREEN)) * 65536 + h - 1) / h;
    let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    send(&[mouse(flags, x as i32, y as i32, 0)])
}

/// Amène la souris au point voulu, assez lentement pour être suivie des yeux.
pub fn glide(to: POINT) -> Outcome<()> {
    let mut from = POINT::default();
    unsafe { GetCursorPos(&mut from) }.map_err(|e| format!("The mouse is not available ({e})."))?;
    let distance = ((to.x - from.x) as f64).hypot((to.y - from.y) as f64);
    // Vitesse rapide : la souris saute directement sur la cible.
    let steps = if super::speed() == 2 {
        1
    } else {
        (distance / 22.0).clamp(1.0, 45.0) as i32
    };
    for i in 1..=steps {
        allowed()?;
        let t = i as f64 / steps as f64;
        let t = t * t * (3.0 - 2.0 * t);
        let at = |a: i32, b: i32| a + ((b - a) as f64 * t).round() as i32;
        place(POINT {
            x: at(from.x, to.x),
            y: at(from.y, to.y),
        })?;
        super::pause_between(STEP.as_millis() as u64);
    }
    Ok(())
}

fn under(p: POINT) -> Outcome<()> {
    allowed()?;
    check(unsafe { WindowFromPoint(p) })
}

pub fn click(p: POINT, button: &str, count: i32) -> Outcome<()> {
    under(p)?;
    let (down, up) = match button {
        "left" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => return Err("button must be left, right or middle.".into()),
    };
    glide(p)?;
    // Ce qui est sous la souris a pu changer pendant le trajet.
    under(p)?;
    for _ in 0..count.clamp(1, 3) {
        send(&[mouse(down, 0, 0, 0)])?;
        std::thread::sleep(Duration::from_millis(40));
        send(&[mouse(up, 0, 0, 0)])?;
        super::pause_between(60);
    }
    Ok(())
}

/// Bouton gauche enfoncé le long du chemin. Il est toujours relâché.
pub fn drag(path: &[POINT]) -> Outcome<()> {
    let [first, rest @ ..] = path else {
        return Err("path needs at least two points.".into());
    };
    if rest.is_empty() {
        return Err("path needs at least two points.".into());
    }
    under(*first)?;
    glide(*first)?;
    under(*first)?;
    send(&[mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0)])?;
    std::thread::sleep(Duration::from_millis(60));
    let moved = rest.iter().try_for_each(|p| glide(*p));
    std::thread::sleep(Duration::from_millis(60));
    send(&[mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)])?;
    moved
}

pub fn scroll(p: POINT, direction: &str, amount: i32) -> Outcome<()> {
    let (flags, sign) = match direction {
        "up" => (MOUSEEVENTF_WHEEL, 1),
        "down" => (MOUSEEVENTF_WHEEL, -1),
        "right" => (MOUSEEVENTF_HWHEEL, 1),
        "left" => (MOUSEEVENTF_HWHEEL, -1),
        _ => return Err("direction must be up, down, left or right.".into()),
    };
    under(p)?;
    glide(p)?;
    for _ in 0..amount.clamp(1, 30) {
        allowed()?;
        send(&[mouse(flags, 0, 0, sign * WHEEL_DELTA as i32)])?;
        super::pause_between(30);
    }
    Ok(())
}

fn key(code: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn stroke(code: VIRTUAL_KEY, up: bool) -> INPUT {
    // Touches du pavé de navigation, à distinguer du pavé numérique.
    let far = [
        VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_INSERT,
        VK_DELETE, VK_LWIN, VK_APPS,
    ];
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if far.contains(&code) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    let scan = unsafe { MapVirtualKeyW(code.0 as u32, MAPVK_VK_TO_VSC) } as u16;
    key(code.0, scan, flags)
}

pub fn write(text: &str) -> Outcome<()> {
    active()?;
    // Environ 50 à 60 secondes maximum à vitesse normale/rapide.
    if text.chars().count() > 2000 {
        return Err("Type at most 2000 characters at a time: split the text.".into());
    }
    let window = unsafe { GetForegroundWindow() };
    let pause = Duration::from_millis(LETTER[super::speed() as usize]);
    for (i, c) in text.replace("\r\n", "\n").chars().enumerate() {
        allowed()?;
        if unsafe { GetForegroundWindow() } != window {
            return Err(format!(
                "Another window came to the front after {i} characters, so typing stopped."
            ));
        }
        let special = match c {
            '\n' => Some(VK_RETURN),
            '\t' => Some(VK_TAB),
            c if c.is_control() => continue,
            _ => None,
        };
        if let Some(code) = special {
            let pressed = send(&[stroke(code, false)]);
            std::thread::sleep(HOLD);
            send(&[stroke(code, true)])?;
            pressed?;
            std::thread::sleep(if code == VK_RETURN { NEWLINE } else { TAB }.max(pause));
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                let pressed = send(&[key(0, *unit, KEYEVENTF_UNICODE)]);
                std::thread::sleep(HOLD);
                send(&[key(0, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)])?;
                pressed?;
            }
            std::thread::sleep(pause);
        }
    }
    Ok(())
}

fn code(name: &str) -> Option<VIRTUAL_KEY> {
    let known = match name {
        "ctrl" | "control" => VK_CONTROL,
        "shift" => VK_SHIFT,
        "alt" => VK_MENU,
        "win" | "windows" | "super" | "meta" | "cmd" => VK_LWIN,
        "enter" | "return" => VK_RETURN,
        "tab" => VK_TAB,
        "esc" | "escape" => VK_ESCAPE,
        "space" => VK_SPACE,
        "backspace" => VK_BACK,
        "delete" | "del" => VK_DELETE,
        "insert" => VK_INSERT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" | "page_up" => VK_PRIOR,
        "pagedown" | "page_down" => VK_NEXT,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "menu" => VK_APPS,
        "plus" => VK_OEM_PLUS,
        "minus" => VK_OEM_MINUS,
        _ => VIRTUAL_KEY(0),
    };
    if known.0 != 0 {
        return Some(known);
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        return (1..=24).contains(&n).then(|| VIRTUAL_KEY(VK_F1.0 + n - 1));
    }
    let mut chars = name.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    // Lettres et chiffres ont un code fixe, les autres dépendent du clavier.
    if c.is_ascii_alphanumeric() {
        return Some(VIRTUAL_KEY(c.to_ascii_uppercase() as u16));
    }
    let found = unsafe { VkKeyScanW(u16::try_from(c as u32).ok()?) };
    (found != -1).then_some(VIRTUAL_KEY(found as u16 & 0xFF))
}

fn codes(combination: &str) -> Outcome<Vec<VIRTUAL_KEY>> {
    combination
        .to_lowercase()
        .split('+')
        .map(|name| {
            code(name.trim()).ok_or_else(|| {
                format!("Unknown key \"{name}\". Examples: enter, ctrl+s, alt+f4, shift+tab.")
            })
        })
        .collect()
}

pub fn press(combination: &str, times: i32) -> Outcome<()> {
    let list = codes(combination)?;
    let windows = list.contains(&VK_LWIN);
    if windows && [VK_R, VK_X].iter().any(|k| list.contains(k)) {
        return Err("The Run box is off limits. Use fsplus open.".into());
    }
    // Un raccourci de Windows ou de changement de fenêtre ne vise pas la fenêtre active.
    let system = windows || list.starts_with(&[VK_MENU, VK_TAB]);
    for _ in 0..times.clamp(1, 50) {
        if system {
            allowed()?;
        } else {
            active()?;
        }
        if list.contains(&VK_ESCAPE) {
            ring::own_escape();
        }
        let down = list.iter().map(|&k| stroke(k, false));
        let up = list.iter().rev().map(|&k| stroke(k, true));
        let pressed = send(&down.collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(30));
        send(&up.collect::<Vec<_>>())?;
        pressed?;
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
        .filter(|(w, _)| *w != crate::window::handle())
        .find(|(_, t)| !wanted.is_empty() && t.to_lowercase().contains(&wanted));
    let Some((window, title)) = found else {
        let titles: Vec<&str> = list.iter().map(|(_, t)| t.as_str()).collect();
        return Err(format!("No such window. Open: {}", titles.join(" | ")));
    };
    unsafe {
        if IsIconic(*window).as_bool() {
            let _ = ShowWindow(*window, SW_RESTORE);
        }
        if !SetForegroundWindow(*window).as_bool() || GetForegroundWindow() != *window {
            // Windows n'accepte qu'après une touche venant de nous.
            send(&[stroke(VK_MENU, false), stroke(VK_MENU, true)])?;
            let _ = SetForegroundWindow(*window);
        }
        std::thread::sleep(Duration::from_millis(150));
        if GetForegroundWindow() != *window {
            return Err("Windows kept another window in front. Click its taskbar button.".into());
        }
    }
    Ok(title.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations() {
        assert_eq!(codes("Ctrl+Shift+s").unwrap(), [VK_CONTROL, VK_SHIFT, VK_S]);
        assert_eq!(codes("f12").unwrap(), [VK_F12]);
        assert_eq!(codes("f").unwrap(), [VK_F]);
        assert!(codes("nothing").is_err());
        assert!(codes("f99").is_err());
    }
}
