//! Verre en direct : capture de ce qui est derrière la fenêtre et envoi d'images JPEG à la page.
//!
//! La page affiche ces images dans un calque derrière son contenu ; ses `backdrop-filter`
//! les réfractent en direct. Capture par `CGWindowListCreateImage` (fenêtres sous la nôtre),
//! encodage JPEG par ImageIO, sans dépendance externe (symboles résolus par `dlsym`).

use crate::objc;
use std::ffi::{c_char, c_void, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Plus grande largeur envoyée à la page.
const MAX_WIDTH: usize = 1440;
/// kCGWindowListOptionIncludingWindow
const WINDOW_INCLUDING: u32 = 1 << 3;
/// kCGWindowListOptionOnScreenBelowWindow
const BELOW_WINDOW: u32 = 1 << 2;
/// kCGWindowImageBoundsIgnoreFraming | kCGWindowImageNominalResolution
const IMAGE_OPTIONS: u32 = 1 | (1 << 4);
/// kCFStringEncodingUTF8
const UTF8: u32 = 0x0800_0100;
/// kCFNumberDoubleType
const NUMBER_DOUBLE: i32 = 13;

static STARTED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicU32 = AtomicU32::new(0);
/// Cadence demandée par la page (bits d'un f64) ; 0 = valeur par défaut.
static FPS: AtomicU64 = AtomicU64::new(0);

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

type BoolFn = unsafe extern "C" fn() -> u8;
type WindowInfoFn = unsafe extern "C" fn(u32, u32) -> *const c_void;
type WindowImageFn = unsafe extern "C" fn(CGRect, u32, u32, u32) -> *mut c_void;
type ImageSizeFn = unsafe extern "C" fn(*mut c_void) -> usize;
type PtrReleaseFn = unsafe extern "C" fn(*mut c_void);
type ColorSpaceFn = unsafe extern "C" fn() -> *mut c_void;
type BitmapContextFn = unsafe extern "C" fn(
    *mut c_void,
    usize,
    usize,
    usize,
    usize,
    *mut c_void,
    u32,
) -> *mut c_void;
type DrawImageFn = unsafe extern "C" fn(*mut c_void, CGRect, *mut c_void);
type ContextImageFn = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type CfReleaseFn = unsafe extern "C" fn(*const c_void);
type ArrayCountFn = unsafe extern "C" fn(*const c_void) -> isize;
type ArrayValueFn = unsafe extern "C" fn(*const c_void, isize) -> *const c_void;
type DictValueFn = unsafe extern "C" fn(*const c_void, *const c_void) -> *const c_void;
type NumberGetFn = unsafe extern "C" fn(*const c_void, i32, *mut c_void) -> u8;
type BoolGetFn = unsafe extern "C" fn(*const c_void) -> u8;
type StringCreateFn =
    unsafe extern "C" fn(*const c_void, *const c_char, u32) -> *const c_void;
type DataCreateFn = unsafe extern "C" fn(*const c_void, isize) -> *mut c_void;
type DataPtrFn = unsafe extern "C" fn(*const c_void) -> *const u8;
type DataLenFn = unsafe extern "C" fn(*const c_void) -> isize;
type DestCreateFn =
    unsafe extern "C" fn(*mut c_void, *const c_void, usize, *const c_void) -> *mut c_void;
type DestAddFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_void);
type DestFinalizeFn = unsafe extern "C" fn(*mut c_void) -> u8;
type DictCreateFn = unsafe extern "C" fn(
    *const c_void,
    *const *const c_void,
    *const *const c_void,
    isize,
    *const c_void,
    *const c_void,
) -> *const c_void;
type NumberCreateFn = unsafe extern "C" fn(*const c_void, i32, *const c_void) -> *const c_void;

#[derive(Clone, Copy)]
struct Ffi {
    preflight: BoolFn,
    request: BoolFn,
    window_info: WindowInfoFn,
    window_image: WindowImageFn,
    image_width: ImageSizeFn,
    image_height: ImageSizeFn,
    image_release: PtrReleaseFn,
    color_space: ColorSpaceFn,
    bitmap_context: BitmapContextFn,
    draw_image: DrawImageFn,
    context_image: ContextImageFn,
    context_release: PtrReleaseFn,
    color_space_release: PtrReleaseFn,
    cf_release: CfReleaseFn,
    array_count: ArrayCountFn,
    array_value: ArrayValueFn,
    dict_value: DictValueFn,
    number_get: NumberGetFn,
    bool_get: BoolGetFn,
    string_create: StringCreateFn,
    data_create: DataCreateFn,
    data_ptr: DataPtrFn,
    data_len: DataLenFn,
    dest_create: DestCreateFn,
    dest_add: DestAddFn,
    dest_finalize: DestFinalizeFn,
    dict_create: DictCreateFn,
    number_create: NumberCreateFn,
    quality_key: *const c_void,
    key_callbacks: *const c_void,
    value_callbacks: *const c_void,
}

// Adresses de fonctions et de constantes système : sans état modifiable.
unsafe impl Send for Ffi {}
unsafe impl Sync for Ffi {}

unsafe fn load() -> Option<Ffi> {
    let sym = objc::sym;
    let quality_key = unsafe {
        let pointer = sym("kCGImageDestinationLossyCompressionQuality");
        if pointer.is_null() {
            ptr::null()
        } else {
            *(pointer as *const *const c_void)
        }
    };
    Some(Ffi {
        preflight: objc::function("CGPreflightScreenCaptureAccess")?,
        request: objc::function("CGRequestScreenCaptureAccess")?,
        window_info: objc::function("CGWindowListCopyWindowInfo")?,
        window_image: objc::function("CGWindowListCreateImage")?,
        image_width: objc::function("CGImageGetWidth")?,
        image_height: objc::function("CGImageGetHeight")?,
        image_release: objc::function("CGImageRelease")?,
        color_space: objc::function("CGColorSpaceCreateDeviceRGB")?,
        bitmap_context: objc::function("CGBitmapContextCreate")?,
        draw_image: objc::function("CGContextDrawImage")?,
        context_image: objc::function("CGBitmapContextCreateImage")?,
        context_release: objc::function("CGContextRelease")?,
        color_space_release: objc::function("CGColorSpaceRelease")?,
        cf_release: objc::function("CFRelease")?,
        array_count: objc::function("CFArrayGetCount")?,
        array_value: objc::function("CFArrayGetValueAtIndex")?,
        dict_value: objc::function("CFDictionaryGetValue")?,
        number_get: objc::function("CFNumberGetValue")?,
        bool_get: objc::function("CFBooleanGetValue")?,
        string_create: objc::function("CFStringCreateWithCString")?,
        data_create: objc::function("CFDataCreateMutable")?,
        data_ptr: objc::function("CFDataGetBytePtr")?,
        data_len: objc::function("CFDataGetLength")?,
        dest_create: objc::function("CGImageDestinationCreateWithData")?,
        dest_add: objc::function("CGImageDestinationAddImage")?,
        dest_finalize: objc::function("CGImageDestinationFinalize")?,
        dict_create: objc::function("CFDictionaryCreate")?,
        number_create: objc::function("CFNumberCreate")?,
        quality_key,
        key_callbacks: sym("kCFTypeDictionaryKeyCallBacks") as *const c_void,
        value_callbacks: sym("kCFTypeDictionaryValueCallBacks") as *const c_void,
    })
}

fn ffi() -> Option<&'static Ffi> {
    static FFI: OnceLock<Option<Ffi>> = OnceLock::new();
    FFI.get_or_init(|| unsafe { load() }).as_ref()
}

/// Numéro de la fenêtre (`-[NSWindow windowNumber]`).
unsafe fn window_number(window: *mut c_void) -> i64 {
    type Msg = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i64;
    type SelReg = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    let Some(sel_reg) = objc::function::<SelReg>("sel_registerName") else {
        return 0;
    };
    let Some(msg) = objc::function::<Msg>("objc_msgSend") else {
        return 0;
    };
    let Ok(name) = CString::new("windowNumber") else {
        return 0;
    };
    msg(window, sel_reg(name.as_ptr()))
}

/// Démarre le verre en direct : `live` `1` si la capture est permise, `0` sinon.
pub unsafe fn start() {
    let Some(f) = ffi().copied() else {
        crate::log::line("verre en direct : cadres système introuvables");
        crate::bridge::send("live", "0");
        return;
    };
    let view = crate::bridge::webview();
    let window = if view.is_null() {
        ptr::null_mut()
    } else {
        objc::objc().id0(view, "window")
    };
    let number = if window.is_null() {
        0
    } else {
        window_number(window).max(0) as u32
    };
    if number == 0 {
        crate::log::line("verre en direct : fenêtre introuvable");
        crate::bridge::send("live", "0");
        return;
    }
    if (f.preflight)() == 0 {
        // Demande l'autorisation (Réglages Système > Confidentialité et sécurité >
        // Enregistrement de l'écran). Elle s'applique au prochain lancement.
        crate::log::line("verre en direct : autorisation d'enregistrement de l'écran absente");
        let _ = (f.request)();
        crate::bridge::send("live", "0");
        return;
    }
    WINDOW.store(number, Ordering::Release);
    crate::bridge::send("live", "1");
    crate::log::line("verre en direct : capture démarrée");
    if !STARTED.swap(true, Ordering::AcqRel) {
        std::thread::spawn(move || capture_loop(f));
    }
}

/// Réglages de la page : `0` met la capture en pause, sinon `1,{sombre},{fps},…`.
pub unsafe fn layout(value: &str) {
    if value.trim() == "0" {
        RUNNING.store(false, Ordering::Release);
        return;
    }
    if let Some(fps) = value.split(',').nth(2).and_then(|v| v.trim().parse::<f64>().ok()) {
        if fps.is_finite() {
            FPS.store(fps.clamp(5.0, 30.0).to_bits(), Ordering::Relaxed);
        }
    }
    RUNNING.store(value.starts_with('1'), Ordering::Release);
}

fn capture_loop(f: Ffi) {
    let mut warned = false;
    loop {
        if !RUNNING.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(80));
            continue;
        }
        let bits = FPS.load(Ordering::Relaxed);
        let fps = if bits == 0 {
            15.0
        } else {
            f64::from_bits(bits).clamp(5.0, 30.0)
        };
        let began = Instant::now();
        let number = WINDOW.load(Ordering::Acquire);
        unsafe {
            if let Some((rect, onscreen)) = window_state(&f, number) {
                if onscreen && rect.size.width >= 8.0 && rect.size.height >= 8.0 {
                    // Fenêtres sous la nôtre uniquement : ce qui est derrière l'application.
                    let image = (f.window_image)(rect, BELOW_WINDOW, number, IMAGE_OPTIONS);
                    if image.is_null() {
                        if !warned {
                            warned = true;
                            crate::log::line("verre en direct : capture impossible");
                        }
                    } else {
                        let (w, h) = ((f.image_width)(image), (f.image_height)(image));
                        let frame = encode(&f, image, w, h);
                        (f.image_release)(image);
                        if let Some(url) = frame {
                            crate::bridge::send_frame(&url);
                        }
                    }
                }
            }
        }
        let budget = Duration::from_secs_f64(1.0 / fps);
        if let Some(rest) = budget.checked_sub(began.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

unsafe fn cf_string(f: &Ffi, text: &str) -> *const c_void {
    let Ok(name) = CString::new(text) else {
        return ptr::null();
    };
    (f.string_create)(ptr::null(), name.as_ptr(), UTF8)
}

unsafe fn dict_number(f: &Ffi, dict: *const c_void, key: *const c_void) -> Option<f64> {
    let value = (f.dict_value)(dict, key);
    if value.is_null() {
        return None;
    }
    let mut number = 0f64;
    let ok = (f.number_get)(value, NUMBER_DOUBLE, &mut number as *mut f64 as *mut c_void);
    (ok != 0).then_some(number)
}

/// Bornes Quartz de notre fenêtre et présence à l'écran, lues dans CGWindowList.
unsafe fn window_state(f: &Ffi, number: u32) -> Option<(CGRect, bool)> {
    let key_bounds = cf_string(f, "kCGWindowBounds");
    let key_onscreen = cf_string(f, "kCGWindowIsOnscreen");
    let key_x = cf_string(f, "X");
    let key_y = cf_string(f, "Y");
    let key_w = cf_string(f, "Width");
    let key_h = cf_string(f, "Height");
    let array = (f.window_info)(WINDOW_INCLUDING, number);
    let mut result = None;
    if !array.is_null() {
        if (f.array_count)(array) > 0 {
            let info = (f.array_value)(array, 0);
            if !info.is_null() {
                let flag = (f.dict_value)(info, key_onscreen);
                let onscreen = !flag.is_null() && (f.bool_get)(flag) != 0;
                let bounds = (f.dict_value)(info, key_bounds);
                if !bounds.is_null() {
                    let (x, y, w, h) = (
                        dict_number(f, bounds, key_x),
                        dict_number(f, bounds, key_y),
                        dict_number(f, bounds, key_w),
                        dict_number(f, bounds, key_h),
                    );
                    if let (Some(x), Some(y), Some(w), Some(h)) = (x, y, w, h) {
                        result = Some((
                            CGRect {
                                origin: CGPoint { x, y },
                                size: CGSize {
                                    width: w,
                                    height: h,
                                },
                            },
                            onscreen,
                        ));
                    }
                }
            }
        }
        (f.cf_release)(array);
    }
    for key in [key_bounds, key_onscreen, key_x, key_y, key_w, key_h] {
        if !key.is_null() {
            (f.cf_release)(key);
        }
    }
    result
}

/// Réduit si besoin, encode en JPEG et renvoie une data URL.
unsafe fn encode(f: &Ffi, image: *mut c_void, width: usize, height: usize) -> Option<String> {
    if width == 0 || height == 0 {
        return None;
    }
    let scale = if width > MAX_WIDTH {
        MAX_WIDTH as f64 / width as f64
    } else {
        1.0
    };
    let tw = ((width as f64 * scale).round() as usize).max(1);
    let th = ((height as f64 * scale).round() as usize).max(1);
    let mut source = image;
    let mut scaled = ptr::null_mut();
    if scale < 1.0 {
        let space = (f.color_space)();
        if space.is_null() {
            return None;
        }
        // kCGImageAlphaPremultipliedLast = 1 ; CG choisit lui-même le format des octets.
        let context = (f.bitmap_context)(ptr::null_mut(), tw, th, 8, 0, space, 1);
        if context.is_null() {
            (f.color_space_release)(space);
            return None;
        }
        let rect = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: tw as f64,
                height: th as f64,
            },
        };
        (f.draw_image)(context, rect, image);
        scaled = (f.context_image)(context);
        (f.context_release)(context);
        (f.color_space_release)(space);
        if scaled.is_null() {
            return None;
        }
        source = scaled;
    }

    let data = (f.data_create)(ptr::null_mut(), 0);
    let uti = cf_string(f, "public.jpeg");
    let mut url = None;
    if !data.is_null() && !uti.is_null() {
        let dest = (f.dest_create)(data, uti, 1, ptr::null_mut());
        if !dest.is_null() {
            // Qualité 0.55 : lisible et léger pour une quinzaine d'images par seconde.
            let quality = 0.55f64;
            let number = (f.number_create)(
                ptr::null_mut(),
                NUMBER_DOUBLE,
                &quality as *const f64 as *const c_void,
            );
            let mut props: *const c_void = ptr::null();
            if !number.is_null() && !f.quality_key.is_null() && !f.key_callbacks.is_null() {
                let keys = [f.quality_key];
                let values = [number];
                props = (f.dict_create)(
                    ptr::null_mut(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    1,
                    f.key_callbacks,
                    f.value_callbacks,
                );
            }
            (f.dest_add)(dest, source, props);
            if (f.dest_finalize)(dest) != 0 {
                let pointer = (f.data_ptr)(data);
                let length = (f.data_len)(data);
                if !pointer.is_null() && length > 0 {
                    let bytes = std::slice::from_raw_parts(pointer, length as usize);
                    url = Some(format!("data:image/jpeg;base64,{}", base64(bytes)));
                }
            }
            if !props.is_null() {
                (f.cf_release)(props);
            }
            if !number.is_null() {
                (f.cf_release)(number);
            }
            (f.cf_release)(dest);
        }
    }
    if !uti.is_null() {
        (f.cf_release)(uti);
    }
    if !data.is_null() {
        (f.cf_release)(data);
    }
    if !scaled.is_null() {
        (f.image_release)(scaled);
    }
    url
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let at = |i: usize| *chunk.get(i).unwrap_or(&0) as u32;
        let n = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            let letter = ABC[(n >> (18 - 6 * i)) as usize & 63] as char;
            out.push(if i <= chunk.len() { letter } else { '=' });
        }
    }
    out
}
