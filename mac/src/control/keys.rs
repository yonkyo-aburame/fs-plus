//! Touches macOS (clavier QWERTY américain) : codes virtuels et modificateurs.

use super::Outcome;

pub const SHIFT: u64 = 0x0002_0000;
pub const CTRL: u64 = 0x0004_0000;
pub const ALT: u64 = 0x0008_0000;
pub const CMD: u64 = 0x0010_0000;

pub const ESCAPE: u16 = 53;

const MOD_CTRL: u16 = 59;
const MOD_SHIFT: u16 = 56;
const MOD_ALT: u16 = 58;
const MOD_CMD: u16 = 55;

fn letter(c: char) -> Option<u16> {
    Some(match c {
        'a' => 0,
        's' => 1,
        'd' => 2,
        'f' => 3,
        'h' => 4,
        'g' => 5,
        'z' => 6,
        'x' => 7,
        'c' => 8,
        'v' => 9,
        'b' => 11,
        'q' => 12,
        'w' => 13,
        'e' => 14,
        'r' => 15,
        'y' => 16,
        't' => 17,
        '1' => 18,
        '2' => 19,
        '3' => 20,
        '4' => 21,
        '6' => 22,
        '5' => 23,
        '=' => 24,
        '9' => 25,
        '7' => 26,
        '-' => 27,
        '8' => 28,
        '0' => 29,
        ']' => 30,
        'o' => 31,
        'u' => 32,
        '[' => 33,
        'i' => 34,
        'p' => 35,
        'l' => 37,
        'j' => 38,
        '\'' => 39,
        'k' => 40,
        ';' => 41,
        '\\' => 42,
        ',' => 43,
        '/' => 44,
        'n' => 45,
        'm' => 46,
        '.' => 47,
        '`' => 50,
        _ => return None,
    })
}

/// Touche avec majuscule implicite (ponctuation américaine).
fn shifted(c: char) -> Option<u16> {
    Some(match c {
        '?' => 44,
        '!' => 18,
        ':' => 41,
        '"' => 39,
        '(' => 25,
        ')' => 20,
        '@' => 19,
        '#' => 20,
        '$' => 21,
        '%' => 23,
        '^' => 22,
        '&' => 26,
        '*' => 28,
        '_' => 27,
        '+' => 24,
        '{' => 33,
        '}' => 30,
        '|' => 42,
        '<' => 43,
        '>' => 47,
        '~' => 50,
        _ => return None,
    })
}

/// Code virtuel et modificateurs supplémentaires d'un nom de touche.
fn key(name: &str) -> Option<(u64, u16)> {
    let named: (&str, u16) = match name {
        "enter" | "return" => ("", 36),
        "tab" => ("", 48),
        "esc" | "escape" => ("", 53),
        "space" => ("", 49),
        "backspace" => ("", 51),
        "delete" | "del" => ("", 117),
        "insert" => ("", 114),
        "home" => ("", 115),
        "end" => ("", 119),
        "pageup" | "page_up" => ("", 116),
        "pagedown" | "page_down" => ("", 121),
        "left" => ("", 123),
        "right" => ("", 124),
        "up" => ("", 126),
        "down" => ("", 125),
        "menu" => ("", 110),
        "plus" => ("shift", 24),
        "minus" => ("", 27),
        _ => ("", 0),
    };
    if named.1 != 0 {
        let flags = if named.0 == "shift" { SHIFT } else { 0 };
        return Some((flags, named.1));
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        let codes = [
            122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79,
            80, 90,
        ];
        return (1..=codes.len() as u16)
            .contains(&n)
            .then(|| (0, codes[(n - 1) as usize]));
    }
    let mut chars = name.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    if let Some(code) = letter(c) {
        return Some((0, code));
    }
    if let Some(code) = shifted(c) {
        return Some((SHIFT, code));
    }
    None
}

/// `ctrl+shift+s` → (modificateurs, code de la touche principale).
pub fn combination(text: &str) -> Outcome<(u64, u16)> {
    let mut flags = 0u64;
    let mut main: Option<u16> = None;
    let mut last_modifier: Option<(u64, u16)> = None;
    for part in text.to_lowercase().split('+') {
        let name = part.trim();
        if name.is_empty() {
            return Err(format!(
                "Unknown key \"{text}\". Examples: enter, cmd+s, cmd+c, shift+tab."
            ));
        }
        let modifier = match name {
            "ctrl" | "control" => Some((CTRL, MOD_CTRL)),
            "shift" => Some((SHIFT, MOD_SHIFT)),
            "alt" | "option" | "opt" => Some((ALT, MOD_ALT)),
            "win" | "windows" | "super" | "meta" | "cmd" | "command" => Some((CMD, MOD_CMD)),
            _ => None,
        };
        if let Some((flag, keycode)) = modifier {
            flags |= flag;
            last_modifier = Some((flag, keycode));
            continue;
        }
        let (extra, code) = key(name).ok_or_else(|| {
            format!("Unknown key \"{name}\". Examples: enter, cmd+s, cmd+c, shift+tab.")
        })?;
        flags |= extra;
        main = Some(code);
    }
    if let Some(code) = main {
        return Ok((flags, code));
    }
    last_modifier
        .map(|(flag, code)| (flag, code))
        .ok_or_else(|| format!("Unknown key \"{text}\". Examples: enter, cmd+s, cmd+c, shift+tab."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations() {
        assert_eq!(combination("Ctrl+Shift+s").unwrap(), (CTRL | SHIFT, 1));
        assert_eq!(combination("cmd+c").unwrap(), (CMD, 8));
        assert_eq!(combination("f12").unwrap(), (0, 111));
        assert_eq!(combination("f").unwrap(), (0, 3));
        assert_eq!(combination("plus").unwrap(), (SHIFT, 24));
        assert!(combination("nothing").is_err());
        assert!(combination("f99").is_err());
        assert!(combination("ctrl+").is_err());
    }
}
