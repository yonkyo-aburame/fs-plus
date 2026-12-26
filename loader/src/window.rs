//! Fenêtre de l'application : barre de titre retirée, verre, et messages de la page.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::OnceLock;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{take_pwstr, WebMessageReceivedEventHandler};
use windows::core::{w, Interface, Result, HSTRING, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, ReleaseCapture, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

const PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/page.js"));
/// Seules pages auxquelles l'addon répond.
const ORIGINS: [&str; 2] = ["http://tauri.localhost/", "https://tauri.localhost/"];
/// DWMWA_COLOR_NONE : pas de liseré.
const NO_BORDER: u32 = 0xFFFF_FFFE;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Fenêtre parente d'origine, transmise par l'application (navigateur du mode Work).
static PARENT: AtomicIsize = AtomicIsize::new(0);

/// Raccourci global Ctrl+Alt+F : montrer ou cacher l'application.
const HOTKEY_ID: i32 = 1;
const HOTKEY_KEY: u32 = 0x46; // F
static HOTKEY: AtomicBool = AtomicBool::new(false);

fn hotkey_marker() -> Option<std::path::PathBuf> {
    Some(crate::log::dir()?.join("hotkey-on"))
}

fn hotkey_saved(on: bool) {
    if let Some(file) = hotkey_marker() {
        let _ = if on {
            std::fs::write(file, "")
        } else {
            std::fs::remove_file(file)
        };
    }
}

/// Enregistre le raccourci. `false` s'il est déjà pris par une autre application.
unsafe fn hotkey_register(window: HWND) -> bool {
    let ok = RegisterHotKey(
        Some(window),
        HOTKEY_ID,
        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
        HOTKEY_KEY,
    )
    .is_ok();
    HOTKEY.store(ok, Relaxed);
    ok
}

unsafe fn hotkey_set(window: HWND, on: bool) -> bool {
    let active = if on {
        HOTKEY.load(Relaxed) || hotkey_register(window)
    } else {
        let _ = UnregisterHotKey(Some(window), HOTKEY_ID);
        HOTKEY.store(false, Relaxed);
        false
    };
    if on && !active {
        crate::log::line("raccourci global indisponible");
    }
    hotkey_saved(active);
    active
}

thread_local! {
    static VIEW: RefCell<Option<ICoreWebView2>> = const { RefCell::new(None) };
}

fn live_message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("FsPlusLiveReady")) })
}

fn control_message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("FsPlusControl")) })
}

fn pc_message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("FsPlusPc")) })
}

fn update_message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("FsPlusUpdate")) })
}

fn work_message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("FsPlusWork")) })
}

/// Fenêtre de l'application, vide avant son ouverture.
pub fn handle() -> HWND {
    HWND(WINDOW.load(Relaxed) as *mut _)
}

/// Fenêtre parente transmise par l'application (pour le navigateur du mode Work).
pub fn parent() -> HWND {
    HWND(PARENT.load(Relaxed) as *mut _)
}

fn tell(message: u32) {
    if !handle().is_invalid() {
        let _ = unsafe { PostMessageW(Some(handle()), message, WPARAM(0), LPARAM(0)) };
    }
}

/// Préviennent la page, depuis n'importe quel fil.
pub fn update_changed() {
    tell(update_message());
}

pub fn control_changed() {
    tell(control_message());
}

/// Une commande de l'IA est terminée.
pub fn pc_answered() {
    tell(pc_message());
}

/// Réponse du mode Work ou du navigateur à envoyer à la page.
pub fn work_changed() {
    tell(work_message());
}

/// Appelé sur le fil de la fenêtre, avant que l'application n'ouvre sa page.
pub unsafe fn attach(controller: &ICoreWebView2Controller, parent: HWND) -> Result<()> {
    let window = GetAncestor(parent, GA_ROOT);
    let view = controller.CoreWebView2()?;
    controller
        .cast::<ICoreWebView2Controller2>()?
        .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
            A: 0,
            R: 0,
            G: 0,
            B: 0,
        })?;
    view.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(PAGE), None)?;

    let handle = window.0 as isize;
    WINDOW.store(handle, Relaxed);
    PARENT.store(parent.0 as isize, Relaxed);
    let mut token = 0;
    view.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let (mut source, mut text) = (PWSTR::null(), PWSTR::null());
            args.Source(&mut source)?;
            let source = take_pwstr(source);
            // Les messages de l'application elle-même ne nous concernent pas.
            if ORIGINS.iter().any(|o| source.starts_with(o))
                && args.TryGetWebMessageAsString(&mut text).is_ok()
            {
                if let Some(message) = take_pwstr(text).strip_prefix("fsplus:") {
                    let (name, value) = message.split_once(':').unwrap_or((message, ""));
                    receive(HWND(handle as *mut _), name, value);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    VIEW.with(|v| *v.borrow_mut() = Some(view));
    style(window);
    // Raccourci choisi lors d'une session précédente.
    if hotkey_marker().is_some_and(|f| f.exists()) && !hotkey_register(window) {
        hotkey_saved(false);
        crate::log::line("raccourci global indisponible");
    }
    Ok(())
}

fn send(name: &str, value: &str) {
    VIEW.with(|v| {
        if let Some(view) = v.borrow().as_ref() {
            let _ = unsafe {
                view.PostWebMessageAsString(&HSTRING::from(format!("fsplus:{name}:{value}")))
            };
        }
    });
}

unsafe fn receive(window: HWND, name: &str, value: &str) {
    match name {
        "ready" => {
            crate::guard::ready();
            crate::control::begin();
            crate::log::line("page prête");
        }
        "action" => action(window, value),
        "start" => {
            let handle = window.0 as isize;
            crate::live::start(window, move |ok| {
                // La réponse part du fil de la fenêtre, seul autorisé à parler à la page.
                let window = Some(HWND(handle as *mut _));
                let _ = PostMessageW(window, live_message(), WPARAM(ok as usize), LPARAM(0));
            });
        }
        "layout" => crate::live::layout(value),
        "wallpaper" => match crate::live::wallpaper() {
            Some(url) => send("wallpaper", &url),
            None => crate::log::line("fond d'écran introuvable"),
        },
        "update" => match value {
            "check" => crate::update::check(std::time::Duration::ZERO, true),
            "install" => crate::update::install(),
            "skip" => crate::update::skip(),
            "page" => crate::update::open_page(),
            "auto" => crate::update::set_auto(true),
            "manual" => crate::update::set_auto(false),
            "alpha" => crate::update::set_alpha(true),
            "stable" => crate::update::set_alpha(false),
            _ => update_changed(),
        },
        "hotkey" => {
            let active = match value {
                "on" => hotkey_set(window, true),
                "off" => hotkey_set(window, false),
                _ => HOTKEY.load(Relaxed),
            };
            send("hotkey", if active { "1" } else { "0" });
        }
        "pc" => crate::control::run(value),
        "control" => match value {
            "on" => crate::control::ask(window),
            "off" => crate::control::stop("off"),
            "resume" => crate::control::resume(),
            "confirm" => crate::control::set_confirm(true),
            "noconfirm" => crate::control::set_confirm(false),
            "slow" => crate::control::set_speed(0),
            "normal" => crate::control::set_speed(1),
            "fast" => crate::control::set_speed(2),
            _ => control_changed(),
        },
        "work" => crate::work::run(value),
        "browse" => crate::browse::handle(value),
        "report" => crate::log::line(&value.chars().take(2000).collect::<String>()),
        _ => {}
    }
}

unsafe fn action(window: HWND, name: &str) {
    let drag = |zone: u32| {
        let _ = ReleaseCapture();
        let _ = PostMessageW(
            Some(window),
            WM_NCLBUTTONDOWN,
            WPARAM(zone as usize),
            LPARAM(0),
        );
    };
    match name {
        "close" => {
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        "minimize" => {
            let _ = ShowWindow(window, SW_MINIMIZE);
        }
        "zoom" => {
            let _ = ShowWindow(
                window,
                if IsZoomed(window).as_bool() {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                },
            );
        }
        "pin" | "unpin" => {
            let place = if name == "pin" {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(window, Some(place), 0, 0, 0, 0, flags);
        }
        "drag" => drag(HTCAPTION),
        "top" => drag(HTTOP),
        _ => {}
    }
}

unsafe extern "system" fn proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match message {
        // Retire la barre de titre, garde les bords invisibles qui redimensionnent.
        WM_NCCALCSIZE if wparam.0 != 0 => {
            let area = &mut (*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
            let top = area.top;
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let hidden = if IsZoomed(hwnd).as_bool() {
                GetSystemMetrics(SM_CYSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER)
            } else {
                0
            };
            (*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0].top = top + hidden;
            result
        }
        // Windows éteint le verre en arrière-plan : on garde le cadre actif.
        WM_NCACTIVATE => DefSubclassProc(hwnd, message, WPARAM(1), lparam),
        WM_WINDOWPOSCHANGED => {
            crate::live::wake();
            DefSubclassProc(hwnd, message, wparam, lparam)
        }
        // Ctrl+Alt+F : montrer ou cacher l'application.
        WM_HOTKEY if wparam.0 == HOTKEY_ID as usize => {
            if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                let restore = IsIconic(hwnd).as_bool();
                let _ = ShowWindow(hwnd, if restore { SW_RESTORE } else { SW_SHOW });
                let _ = SetForegroundWindow(hwnd);
            }
            LRESULT(0)
        }
        _ if message == pc_message() => {
            for answer in crate::control::answers() {
                send("pc", &answer);
            }
            LRESULT(0)
        }
        _ if message == control_message() => {
            let state = format!(
                "{}|{}|{}",
                crate::control::status(),
                crate::control::confirm_on() as u8,
                crate::control::speed()
            );
            send("control", &state);
            LRESULT(0)
        }
        _ if message == update_message() => {
            send("update", &crate::update::describe());
            LRESULT(0)
        }
        _ if message == live_message() => {
            send("live", if wparam.0 != 0 { "1" } else { "0" });
            LRESULT(0)
        }
        _ if message == work_message() => {
            for answer in crate::work::answers() {
                send("work", &answer);
            }
            LRESULT(0)
        }
        _ => DefSubclassProc(hwnd, message, wparam, lparam),
    }
}

unsafe fn style(window: HWND) {
    let _ = SetWindowSubclass(window, Some(proc), 0xF5, 0);
    let set = |attribute, value: u32| {
        let _ = DwmSetWindowAttribute(window, attribute, &value as *const _ as *const _, 4);
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
    set(DWMWA_BORDER_COLOR, NO_BORDER);
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    let _ = DwmExtendFrameIntoClientArea(window, &margins);
    // Flou de Windows 11, visible seulement avant le premier rendu du verre.
    set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW.0 as u32);
    let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    let _ = SetWindowPos(window, None, 0, 0, 0, 0, flags);
}
