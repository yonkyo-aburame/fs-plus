//! Arrêt d'urgence : Échap deux fois de suite pendant que le contrôle est actif.
//! Une écoute des touches (CGEventTap, en lecture seule) tourne en arrière-plan.

use super::ffi::{self, function};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::OnceLock;
use std::time::Instant;

type TapCallback = unsafe extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void;
type TapCreateFn =
    unsafe extern "C" fn(u32, u32, u32, u64, TapCallback, *mut c_void) -> *mut c_void;
type PortSourceFn = unsafe extern "C" fn(*mut c_void, i32, *mut c_void) -> *mut c_void;
type RunLoopGetFn = unsafe extern "C" fn() -> *mut c_void;
type RunLoopAddFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_void);
type RunLoopRunFn = unsafe extern "C" fn();
type FieldFn = unsafe extern "C" fn(*mut c_void, u32) -> i64;

struct Tap {
    create: TapCreateFn,
    port_source: PortSourceFn,
    run_loop: RunLoopGetFn,
    add_source: RunLoopAddFn,
    run: RunLoopRunFn,
    field: FieldFn,
}

static TAP: OnceLock<Option<Tap>> = OnceLock::new();

fn tap_api() -> Option<&'static Tap> {
    TAP.get_or_init(|| unsafe {
        Some(Tap {
            create: function("CGEventTapCreate")?,
            port_source: function("CFMachPortCreateRunLoopSource")?,
            run_loop: function("CFRunLoopGetCurrent")?,
            add_source: function("CFRunLoopAddSource")?,
            run: function("CFRunLoopRun")?,
            field: function("CGEventGetIntegerValueField")?,
        })
    })
    .as_ref()
}

fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

static OWN_ESCAPE: AtomicU64 = AtomicU64::new(0);
static LAST_ESCAPE: AtomicU64 = AtomicU64::new(0);

/// Échap pressé par l'IA elle-même : à ne pas prendre pour un arrêt.
pub fn own_escape() {
    OWN_ESCAPE.store(now() + 500, SeqCst);
}

unsafe extern "C" fn callback(
    _proxy: *mut c_void,
    _kind: u32,
    event: *mut c_void,
    _user: *mut c_void,
) -> *mut c_void {
    let _ = std::panic::catch_unwind(|| {
        let Some(api) = tap_api() else {
            return;
        };
        let code = (api.field)(event, 9); // kCGKeyboardEventKeycode
        if code != 53 {
            return;
        }
        let time = now();
        if time <= OWN_ESCAPE.load(SeqCst) {
            return;
        }
        let last = LAST_ESCAPE.swap(time, SeqCst);
        if time.saturating_sub(last) < 800 {
            super::stop("stopped");
        }
    });
    event
}

/// Démarre l'écoute de la touche Échap (une seule écoute par application).
pub fn start() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let Some(api) = tap_api() else {
            crate::log::line("surveillance Échap indisponible");
            return;
        };
        unsafe {
            // L'autorisation Accessibilité peut arriver après l'accord : on réessaie.
            for attempt in 0..60 {
                // kCGSessionEventTap, kCGHeadInsertEventTap, kCGEventTapOptionListenOnly,
                // masque kCGEventKeyDown.
                let tap = (api.create)(1, 0, 1, 1 << 10, callback, ptr::null_mut());
                if !tap.is_null() {
                    let source = (api.port_source)(ptr::null_mut(), 0, tap);
                    if source.is_null() {
                        return;
                    }
                    let run_loop = (api.run_loop)();
                    let modes = ffi::constant("kCFRunLoopCommonModes");
                    if run_loop.is_null() || modes.is_null() {
                        return;
                    }
                    (api.add_source)(run_loop, source, modes as *const c_void);
                    crate::log::line("surveillance Échap active");
                    (api.run)();
                    return;
                }
                if attempt == 0 {
                    crate::log::line(
                        "surveillance Échap en attente de l'autorisation Accessibilité",
                    );
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        }
    });
}
