//! Boutons de fenêtre, raccourci global et fond d'écran.

use crate::objc;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::OnceLock;

static HOTKEY_REF: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static HOTKEY_ON: AtomicBool = AtomicBool::new(false);
static HOTKEY_HANDLER: AtomicBool = AtomicBool::new(false);

/// Actions des boutons de fenêtre de la page.
pub unsafe fn action(name: &str) {
    let o = objc::objc();
    let view = crate::bridge::webview();
    if view.is_null() {
        return;
    }
    let window = o.id0(view, "window");
    if window.is_null() {
        return;
    }
    match name {
        "close" => o.void0(window, "close"),
        "minimize" => o.void1(window, "miniaturize:", ptr::null_mut()),
        "zoom" => o.void1(window, "zoom:", ptr::null_mut()),
        // Niveau flottant : la fenêtre reste au-dessus des autres.
        "pin" => o.set_level(window, 3),
        "unpin" => o.set_level(window, 0),
        "drag" | "top" => {
            let app = o.id0(o.class("NSApplication"), "sharedApplication");
            let event = o.id0(app, "currentEvent");
            if !event.is_null() {
                o.void1(window, "performWindowDragWithEvent:", event);
            }
        }
        _ => {}
    }
}

// --- Raccourci global Ctrl+Option+F ------------------------------------------------------

#[repr(C)]
struct EventTypeSpec {
    event_class: u32,
    event_kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

type HotkeyProc = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[derive(Clone, Copy)]
struct Carbon {
    register:
        unsafe extern "C" fn(u32, u32, HotKeyId, *mut c_void, u32, *mut *mut c_void) -> i32,
    unregister: unsafe extern "C" fn(*mut c_void) -> i32,
    install: unsafe extern "C" fn(
        *mut c_void,
        HotkeyProc,
        usize,
        *const EventTypeSpec,
        *mut c_void,
        *mut *mut c_void,
    ) -> i32,
    target: unsafe extern "C" fn() -> *mut c_void,
    get_param: unsafe extern "C" fn(
        *mut c_void,
        u32,
        u32,
        *mut u32,
        usize,
        *mut usize,
        *mut c_void,
    ) -> i32,
}

const EVENT_CLASS_KEYBOARD: u32 = 0x6B65_7962; // 'keyb'
const EVENT_HOTKEY_PRESSED: u32 = 5;
const EVENT_PARAM_DIRECT_OBJECT: u32 = 0x2D2D_2D2D; // '----'
const TYPE_EVENT_HOTKEY_ID: u32 = 0x686B_6964; // 'hkid'
const CONTROL_KEY: u32 = 0x1000;
const OPTION_KEY: u32 = 0x0800;
const KEY_F: u32 = 3;
const SIGNATURE: u32 = 0x4653_504C; // 'FSPL'

fn carbon() -> Option<Carbon> {
    static CARBON: OnceLock<Option<Carbon>> = OnceLock::new();
    *CARBON.get_or_init(|| unsafe {
        Some(Carbon {
            register: objc::function("RegisterEventHotKey")?,
            unregister: objc::function("UnregisterEventHotKey")?,
            install: objc::function("InstallEventHandler")?,
            target: objc::function("GetApplicationEventTarget")?,
            get_param: objc::function("GetEventParameter")?,
        })
    })
}

fn marker() -> Option<PathBuf> {
    Some(crate::log::dir()?.join("hotkey-on"))
}

fn saved(on: bool) {
    if let Some(file) = marker() {
        let _ = if on {
            std::fs::write(file, "")
        } else {
            std::fs::remove_file(file)
        };
    }
}

unsafe fn toggle_app() {
    let o = objc::objc();
    let app = o.id0(o.class("NSApplication"), "sharedApplication");
    if app.is_null() {
        return;
    }
    if o.bool0(app, "isHidden") {
        o.void1(app, "unhide:", ptr::null_mut());
        o.activate(app);
    } else {
        o.void1(app, "hide:", ptr::null_mut());
    }
}

extern "C" fn hotkey_handler(_call: *mut c_void, event: *mut c_void, _user: *mut c_void) -> i32 {
    let _ = std::panic::catch_unwind(|| unsafe {
        let Some(c) = carbon() else {
            return;
        };
        let mut identity = HotKeyId {
            signature: 0,
            id: 0,
        };
        let mut size = 0usize;
        let status = (c.get_param)(
            event,
            EVENT_PARAM_DIRECT_OBJECT,
            TYPE_EVENT_HOTKEY_ID,
            ptr::null_mut(),
            std::mem::size_of::<HotKeyId>(),
            &mut size,
            &mut identity as *mut _ as *mut c_void,
        );
        if status == 0 && identity.signature == SIGNATURE {
            toggle_app();
        }
    });
    0
}

/// Enregistre le raccourci. `false` s'il est déjà pris par une autre application.
unsafe fn register() -> bool {
    if !HOTKEY_REF.load(Ordering::Acquire).is_null() {
        return true;
    }
    let Some(c) = carbon() else {
        crate::log::line("raccourci global indisponible");
        return false;
    };
    let target = (c.target)();
    if target.is_null() {
        return false;
    }
    if !HOTKEY_HANDLER.swap(true, Ordering::AcqRel) {
        let spec = EventTypeSpec {
            event_class: EVENT_CLASS_KEYBOARD,
            event_kind: EVENT_HOTKEY_PRESSED,
        };
        let mut handler = ptr::null_mut();
        let status = (c.install)(
            target,
            hotkey_handler,
            1,
            &spec,
            ptr::null_mut(),
            &mut handler,
        );
        if status != 0 {
            HOTKEY_HANDLER.store(false, Ordering::Release);
            crate::log::line("raccourci global indisponible");
            return false;
        }
    }
    let mut reference = ptr::null_mut();
    let identity = HotKeyId {
        signature: SIGNATURE,
        id: 1,
    };
    let status = (c.register)(
        KEY_F,
        CONTROL_KEY | OPTION_KEY,
        identity,
        target,
        0,
        &mut reference,
    );
    if status != 0 || reference.is_null() {
        crate::log::line("raccourci global indisponible");
        return false;
    }
    HOTKEY_REF.store(reference, Ordering::Release);
    true
}

unsafe fn unregister() {
    let reference = HOTKEY_REF.swap(ptr::null_mut(), Ordering::AcqRel);
    if !reference.is_null() {
        if let Some(c) = carbon() {
            let _ = (c.unregister)(reference);
        }
    }
}

/// `on`, `off` ou `status` demandé par la page.
pub unsafe fn hotkey_command(value: &str) {
    let active = match value {
        "on" => {
            let ok = register();
            HOTKEY_ON.store(ok, Ordering::Relaxed);
            saved(ok);
            ok
        }
        "off" => {
            unregister();
            HOTKEY_ON.store(false, Ordering::Relaxed);
            saved(false);
            false
        }
        _ => HOTKEY_ON.load(Ordering::Relaxed),
    };
    crate::bridge::send("hotkey", if active { "1" } else { "0" });
}

/// Reprend le raccourci choisi lors d'une session précédente.
pub unsafe fn resume_hotkey() {
    if HOTKEY_ON.load(Ordering::Relaxed) {
        return;
    }
    if marker().is_some_and(|f| f.exists()) {
        let ok = register();
        HOTKEY_ON.store(ok, Ordering::Relaxed);
        if !ok {
            saved(false);
        }
    }
}

// --- Fond d'écran -----------------------------------------------------------------------

/// Photo du fond d'écran en `data:`, pour le verre sans rendu en direct.
pub fn wallpaper() -> Option<String> {
    static CACHE: OnceLock<Option<String>> = OnceLock::new();
    CACHE.get_or_init(compute_wallpaper).clone()
}

fn compute_wallpaper() -> Option<String> {
    let source = unsafe { wallpaper_path()? };
    let tmp = crate::log::dir()?.join("wallpaper.jpg");
    let status = Command::new("/usr/bin/sips")
        .args([
            "-s",
            "format",
            "jpeg",
            "-s",
            "formatOptions",
            "72",
            "-Z",
            "1680",
        ])
        .arg(&source)
        .arg("--out")
        .arg(&tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    let bytes = std::fs::read(&tmp).ok()?;
    let _ = std::fs::remove_file(&tmp);
    if bytes.is_empty() || bytes.len() > 12 << 20 {
        return None;
    }
    Some(format!("data:image/jpeg;base64,{}", base64(&bytes)))
}

unsafe fn wallpaper_path() -> Option<String> {
    let o = objc::objc();
    if !o.ready() {
        return None;
    }
    let workspace = o.id0(o.class("NSWorkspace"), "sharedWorkspace");
    if workspace.is_null() {
        return None;
    }
    let screen = o.id0(o.class("NSScreen"), "mainScreen");
    let url = o.id1(workspace, "desktopImageURLForScreen:", screen);
    if url.is_null() {
        return None;
    }
    let path = o.id0(url, "path");
    o.text(path)
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let at = |i: usize| *c.get(i).unwrap_or(&0) as u32;
        let n = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            let letter = ABC[(n >> (18 - 6 * i)) as usize & 63] as char;
            out.push(if i <= c.len() { letter } else { '=' });
        }
    }
    out
}
