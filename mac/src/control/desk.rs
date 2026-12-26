//! Ce que l'IA voit sur macOS : captures d'écran, fenêtres ouvertes, lancement des applications.

use super::ffi::{
    self, cf, function, CFArrayRef, CFDictionaryRef, CGColorSpaceRef, CGContextRef, CGImageRef,
    CGPoint, CGRect,
};
use super::Outcome;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::{Mutex, OnceLock};

/// Plus grand côté des captures : lisible, sans ralentir la conversation.
const MAX_SIDE: f64 = 1366.0;

/// Écran montré par la dernière capture. Les coordonnées de l'IA sont celles de cette image.
/// L'unité est le point d'écran (coordonnées globales, origine en haut à gauche).
#[derive(Clone, Copy)]
pub struct View {
    pub area: CGRect,
    scale: f64,
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);

impl View {
    fn new(area: CGRect) -> Self {
        let side = area.size.width.max(area.size.height).max(1.0);
        Self {
            area,
            scale: (MAX_SIDE / side).min(1.0),
        }
    }

    pub fn image(&self) -> (u32, u32) {
        let size = |n: f64| ((n * self.scale).round() as u32).max(1);
        (size(self.area.size.width), size(self.area.size.height))
    }

    /// Point de l'image vers point de l'écran.
    pub fn screen(&self, x: f64, y: f64) -> Outcome<CGPoint> {
        let (w, h) = self.image();
        if !(0.0..=w as f64).contains(&x) || !(0.0..=h as f64).contains(&y) {
            return Err(format!(
                "({x}, {y}) is outside the screenshot, which is {w}x{h}."
            ));
        }
        let place = |n: f64, from: f64, to: f64| -> f64 {
            (from + (n + 0.5) / self.scale).clamp(from, to - 1.0)
        };
        let area = self.area;
        Ok(CGPoint {
            x: place(x, area.origin.x, area.origin.x + area.size.width),
            y: place(y, area.origin.y, area.origin.y + area.size.height),
        })
    }

    /// Point de l'écran vers point de l'image, s'il y est.
    pub fn inside(&self, p: CGPoint) -> Option<(i32, i32)> {
        let a = &self.area;
        let seen = p.x >= a.origin.x
            && p.y >= a.origin.y
            && p.x < a.origin.x + a.size.width
            && p.y < a.origin.y + a.size.height;
        let fx = |n: f64, from: f64| ((n - from) * self.scale) as i32;
        seen.then(|| (fx(p.x, a.origin.x), fx(p.y, a.origin.y)))
    }
}

/// Écran de la dernière capture.
pub fn view() -> Outcome<View> {
    VIEW.lock()
        .ok()
        .and_then(|v| *v)
        .ok_or_else(|| "Call screenshot first: coordinates are those of its image.".into())
}

fn set_view(view: View) {
    *VIEW.lock().unwrap_or_else(|e| e.into_inner()) = Some(view);
}

// --- CoreGraphics ------------------------------------------------------------------------

type MainDisplayFn = unsafe extern "C" fn() -> u32;
type ActiveDisplaysFn = unsafe extern "C" fn(u32, *mut u32, *mut u32) -> i32;
type DisplayBoundsFn = unsafe extern "C" fn(u32) -> CGRect;
type WindowInfoFn = unsafe extern "C" fn(u32, u32) -> CFArrayRef;
type WindowImageFn = unsafe extern "C" fn(CGRect, u32, u32, u32) -> CGImageRef;
type ImageReleaseFn = unsafe extern "C" fn(CGImageRef);
type BitmapCreateFn =
    unsafe extern "C" fn(*mut u8, usize, usize, usize, usize, CGColorSpaceRef, u32) -> CGContextRef;
type ContextDrawFn = unsafe extern "C" fn(CGContextRef, CGRect, CGImageRef);
type ContextImageFn = unsafe extern "C" fn(CGContextRef) -> CGImageRef;
type ContextReleaseFn = unsafe extern "C" fn(CGContextRef);
type ColorSpaceCreateFn = unsafe extern "C" fn() -> CGColorSpaceRef;
type ColorSpaceReleaseFn = unsafe extern "C" fn(CGColorSpaceRef);
type DestCreateFn = unsafe extern "C" fn(
    ffi::CFMutableDataRef,
    ffi::CFTypeRef,
    usize,
    *const ffi::CFTypeRef,
) -> *mut std::ffi::c_void;
type DestAddFn = unsafe extern "C" fn(*mut std::ffi::c_void, CGImageRef, CFDictionaryRef);
type DestFinalizeFn = unsafe extern "C" fn(*mut std::ffi::c_void) -> u8;
type PreflightFn = unsafe extern "C" fn() -> u8;

struct Cg {
    main_display: MainDisplayFn,
    active_displays: ActiveDisplaysFn,
    display_bounds: DisplayBoundsFn,
    window_info: WindowInfoFn,
    window_image: WindowImageFn,
    image_release: ImageReleaseFn,
    bitmap_create: BitmapCreateFn,
    context_draw: ContextDrawFn,
    context_image: ContextImageFn,
    context_release: ContextReleaseFn,
    color_space_create: ColorSpaceCreateFn,
    color_space_release: ColorSpaceReleaseFn,
    dest_create: DestCreateFn,
    dest_add: DestAddFn,
    dest_finalize: DestFinalizeFn,
    jpeg_quality_key: ffi::CFTypeRef,
}

unsafe impl Send for Cg {}
unsafe impl Sync for Cg {}

static CG: OnceLock<Option<Cg>> = OnceLock::new();

fn cg() -> Option<&'static Cg> {
    CG.get_or_init(|| unsafe {
        Some(Cg {
            main_display: function("CGMainDisplayID")?,
            active_displays: function("CGGetActiveDisplayList")?,
            display_bounds: function("CGDisplayBounds")?,
            window_info: function("CGWindowListCopyWindowInfo")?,
            window_image: function("CGWindowListCreateImage")?,
            image_release: function("CGImageRelease")?,
            bitmap_create: function("CGBitmapContextCreate")?,
            context_draw: function("CGContextDrawImage")?,
            context_image: function("CGBitmapContextCreateImage")?,
            context_release: function("CGContextRelease")?,
            color_space_create: function("CGColorSpaceCreateDeviceRGB")?,
            color_space_release: function("CGColorSpaceRelease")?,
            dest_create: function("CGImageDestinationCreateWithData")?,
            dest_add: function("CGImageDestinationAddImage")?,
            dest_finalize: function("CGImageDestinationFinalize")?,
            jpeg_quality_key: ffi::constant("kCGImageDestinationLossyCompressionQuality"),
        })
    })
    .as_ref()
}

// --- Écrans ------------------------------------------------------------------------------

/// Écrans actifs : identifiant et rectangle, le principal d'abord.
pub fn screens() -> Vec<(u32, CGRect)> {
    let Some(api) = cg() else {
        return Vec::new();
    };
    unsafe {
        let mut ids = [0u32; 16];
        let mut count = 0u32;
        let status = (api.active_displays)(ids.len() as u32, ids.as_mut_ptr(), &mut count);
        if status != 0 {
            return Vec::new();
        }
        let mut list: Vec<(u32, CGRect)> = ids[..count.min(ids.len() as u32) as usize]
            .iter()
            .map(|&id| (id, (api.display_bounds)(id)))
            .collect();
        let main = (api.main_display)();
        list.sort_by_key(|(id, r)| (*id != main, r.origin.x as i64, r.origin.y as i64));
        list
    }
}

/// Choisit l'écran à montrer : celui demandé, sinon celui de la souris, sinon le principal.
pub fn aim(screen: Option<usize>) -> Outcome<View> {
    let list = screens();
    if list.is_empty() {
        return Err("No screen available.".into());
    }
    let area = match screen {
        Some(n) => list
            .get(n.wrapping_sub(1))
            .map(|(_, r)| *r)
            .ok_or_else(|| format!("There are {} screens, numbered from 1.", list.len()))?,
        None => {
            let mouse = super::input::location().unwrap_or_default();
            list.iter()
                .find(|(_, r)| r.contains(mouse))
                .map(|(_, r)| *r)
                .unwrap_or(list[0].1)
        }
    };
    let view = View::new(area);
    set_view(view);
    Ok(view)
}

// --- Capture -----------------------------------------------------------------------------

/// Autorisation « Enregistrement de l'écran » déjà accordée ?
pub fn screen_access() -> bool {
    unsafe {
        function::<PreflightFn>("CGPreflightScreenCaptureAccess")
            .map(|f| f() != 0)
            .unwrap_or(false)
    }
}

/// Demande l'autorisation « Enregistrement de l'écran » (macOS ouvre ses réglages).
pub fn request_screen_access() -> bool {
    unsafe {
        function::<PreflightFn>("CGRequestScreenCaptureAccess")
            .map(|f| f() != 0)
            .unwrap_or(false)
    }
}

const SCREEN_RECORDING: &str = "Screen Recording permission is missing for FS Plus. Enable it in \
    System Settings > Privacy & Security > Screen Recording, then try again.";

/// Capture JPEG de l'écran choisi.
pub fn picture(view: &View) -> Outcome<Vec<u8>> {
    if !screen_access() {
        return Err(SCREEN_RECORDING.into());
    }
    shoot(view.area, 1, 0, 0, view)
}

/// Capture d'un rectangle de l'écran, réduite à la taille de `view`, en JPEG.
fn shoot(rect: CGRect, option: u32, window: u32, image_option: u32, view: &View) -> Outcome<Vec<u8>> {
    let Some(api) = cg() else {
        return Err("Screenshot failed (CoreGraphics unavailable).".into());
    };
    unsafe {
        let image = (api.window_image)(rect, option, window, image_option);
        if image.is_null() {
            return Err("The screen cannot be captured now, it may be locked.".into());
        }
        let (w, h) = view.image();
        let scaled = scale(api, image, w, h);
        (api.image_release)(image);
        let Some(scaled) = scaled else {
            return Err("Screenshot failed (scaling).".into());
        };
        let bytes = jpeg(api, scaled, 0.75);
        (api.image_release)(scaled);
        bytes.ok_or_else(|| "Screenshot failed (JPEG).".into())
    }
}

unsafe fn scale(api: &Cg, image: CGImageRef, w: u32, h: u32) -> Option<CGImageRef> {
    let space = (api.color_space_create)();
    if space.is_null() {
        return None;
    }
    // kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little (BGRA).
    let context = (api.bitmap_create)(
        ptr::null_mut(),
        w as usize,
        h as usize,
        8,
        (w as usize) * 4,
        space,
        2 | (2 << 12),
    );
    (api.color_space_release)(space);
    if context.is_null() {
        return None;
    }
    (api.context_draw)(
        context,
        CGRect::new(0.0, 0.0, w as f64, h as f64),
        image,
    );
    let out = (api.context_image)(context);
    (api.context_release)(context);
    (!out.is_null()).then_some(out)
}

unsafe fn jpeg(api: &Cg, image: CGImageRef, quality: f64) -> Option<Vec<u8>> {
    let cf = cf()?;
    let data = cf.data_create();
    if data.is_null() {
        return None;
    }
    let uti = cf.string("public.jpeg");
    let dest = (api.dest_create)(data, uti, 1, ptr::null());
    cf.release(uti);
    if dest.is_null() {
        cf.release(data);
        return None;
    }
    let number = cf.number_create_f64(quality);
    let mut properties: CFDictionaryRef = ptr::null();
    if !number.is_null() && !api.jpeg_quality_key.is_null() {
        let keys: [ffi::CFTypeRef; 1] = [api.jpeg_quality_key];
        let values: [ffi::CFTypeRef; 1] = [number];
        properties = cf.dictionary(&keys, &values);
    }
    (api.dest_add)(dest, image, properties);
    if !properties.is_null() {
        cf.release(properties);
    }
    if !number.is_null() {
        cf.release(number);
    }
    let ok = (api.dest_finalize)(dest) != 0;
    cf.release(dest);
    let bytes = if ok { cf.data_bytes(data) } else { Vec::new() };
    cf.release(data);
    (!bytes.is_empty()).then_some(bytes)
}

// --- Fenêtres ----------------------------------------------------------------------------

/// Fenêtre d'application visible.
#[derive(Clone)]
pub struct WinInfo {
    pub id: u32,
    pub title: String,
    pub owner: String,
    pub pid: i32,
    pub bounds: CGRect,
}

const ON_SCREEN_ONLY: u32 = 1;
const EXCLUDE_DESKTOP: u32 = 1 << 4;
const INCLUDING_WINDOW: u32 = 1 << 3;
const BOUNDS_IGNORE_FRAMING: u32 = 1;

/// Fenêtres d'applications, de la plus proche à la plus lointaine.
pub fn windows() -> Vec<WinInfo> {
    let (Some(api), Some(cf)) = (cg(), cf()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    unsafe {
        let array = (api.window_info)(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0);
        if array.is_null() {
            return out;
        }
        let count = cf.array_count(array);
        for i in 0..count {
            let dict = cf.array_get(array, i) as CFDictionaryRef;
            let layer = cf.dict_i64(dict, "kCGWindowLayer").unwrap_or(-1);
            if layer != 0 {
                continue;
            }
            let id = cf.dict_i64(dict, "kCGWindowNumber").unwrap_or(0) as u32;
            let pid = cf.dict_i64(dict, "kCGWindowOwnerPID").unwrap_or(0) as i32;
            let name = cf.dict_text(dict, "kCGWindowName").unwrap_or_default();
            let owner = cf.dict_text(dict, "kCGWindowOwnerName").unwrap_or_default();
            let Some(bounds) = window_bounds(cf, dict) else {
                continue;
            };
            if id == 0 || bounds.size.width < 1.0 || bounds.size.height < 1.0 {
                continue;
            }
            let title = if name.trim().is_empty() {
                owner.clone()
            } else {
                name
            };
            if title.trim().is_empty() {
                continue;
            }
            out.push(WinInfo {
                id,
                title,
                owner,
                pid,
                bounds,
            });
        }
        cf.release(array);
    }
    out
}

unsafe fn window_bounds(cf: &ffi::Cf, dict: CFDictionaryRef) -> Option<CGRect> {
    let bounds = cf.get(dict, "kCGWindowBounds") as CFDictionaryRef;
    if !cf.is_dict(bounds) {
        return None;
    }
    Some(CGRect::new(
        cf.dict_f64(bounds, "X")?,
        cf.dict_f64(bounds, "Y")?,
        cf.dict_f64(bounds, "Width")?,
        cf.dict_f64(bounds, "Height")?,
    ))
}

/// Capture JPEG d'une seule fenêtre, choisie par une partie de son titre.
/// La vue mémorisée devient celle de cette fenêtre : les coordonnées suivantes
/// sont celles de son image, comme pour une capture d'écran.
pub fn window_picture(needle: &str) -> Outcome<(Vec<u8>, String)> {
    let wanted = needle.trim();
    if wanted.is_empty() {
        return Err("Give part of the window title. See: fsplus help".into());
    }
    if !screen_access() {
        return Err(SCREEN_RECORDING.into());
    }
    let lower = wanted.to_lowercase();
    let list = windows();
    let found = list.iter().find(|w| w.title.to_lowercase().contains(&lower));
    let Some(win) = found else {
        let names: Vec<String> = list
            .iter()
            .take(12)
            .map(|w| format!("\"{}\"", w.title.chars().take(60).collect::<String>()))
            .collect();
        let names = if names.is_empty() {
            "(none)".to_owned()
        } else {
            names.join(", ")
        };
        return Err(format!(
            "No open window has \"{wanted}\" in its title. Open windows: {names}"
        ));
    };
    if win.bounds.size.width < 8.0 || win.bounds.size.height < 8.0 {
        return Err(format!("The window \"{}\" is too small to capture.", win.title));
    }
    let view = View::new(win.bounds);
    let picture = shoot(win.bounds, INCLUDING_WINDOW, win.id, BOUNDS_IGNORE_FRAMING, &view)
        .map_err(|e| format!("The window \"{}\" cannot be captured now ({e}).", win.title))?;
    set_view(view);
    Ok((picture, win.title.clone()))
}

/// Fenêtre d'application sous un point de l'écran, s'il y en a une.
pub fn window_at(point: CGPoint) -> Option<WinInfo> {
    windows().into_iter().find(|w| w.bounds.contains(point))
}

// --- Applications ------------------------------------------------------------------------

/// Noms français et anglais des applications les plus demandées, vers le nom macOS.
const SAME: [(&str, &str); 9] = [
    ("notepad", "textedit"),
    ("bloc-notes", "textedit"),
    ("calculator", "calculator"),
    ("calculatrice", "calculator"),
    ("file explorer", "finder"),
    ("explorateur de fichiers", "finder"),
    ("explorer", "finder"),
    ("settings", "system settings"),
    ("paramètres", "system settings"),
];

fn app_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join("Applications"));
    }
    dirs
}

/// Applications installées : nom affiché et chemin du paquet.
fn applications() -> Vec<(String, PathBuf)> {
    let mut list: Vec<(String, PathBuf)> = Vec::new();
    for dir in app_dirs() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".app") {
                continue;
            }
            let display = name.trim_end_matches(".app").to_owned();
            if !list.iter().any(|(n, _)| n.eq_ignore_ascii_case(&display)) {
                list.push((display, path));
            }
        }
    }
    list
}

/// Lance une application installée. Renvoie son nom exact.
pub fn open(name: &str) -> Outcome<String> {
    let wanted = name.trim().trim_end_matches(".app").to_lowercase();
    if wanted.is_empty() {
        return Err("Give the name of the app.".into());
    }
    let other = SAME.iter().find_map(|&(a, b)| match wanted.as_str() {
        w if w == a => Some(b),
        w if w == b => Some(a),
        _ => None,
    });
    // Finder n'est pas dans /Applications : il vit dans CoreServices.
    if wanted == "finder" || other == Some("finder") {
        let status = Command::new("/usr/bin/open")
            .arg("/System/Library/CoreServices/Finder.app")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("The app cannot be opened ({e})."))?;
        if status.success() {
            return Ok("Finder".to_owned());
        }
        return Err("macOS could not open Finder.".into());
    }
    let list = applications();
    let find = |test: &dyn Fn(&str) -> bool| list.iter().find(|(n, _)| test(&n.to_lowercase()));
    let found = find(&|n| n == wanted || Some(n) == other)
        .or_else(|| find(&|n| n.starts_with(&wanted)))
        .or_else(|| find(&|n| n.contains(&wanted)));
    let Some((display, path)) = found else {
        let mut names: Vec<&str> = list.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        names.truncate(120);
        return Err(format!(
            "No app is called \"{name}\". Installed: {}",
            names.join(", ")
        ));
    };
    let status = Command::new("/usr/bin/open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("The app cannot be opened ({e})."))?;
    if !status.success() {
        return Err("macOS could not open it.".into());
    }
    Ok(display.clone())
}

/// Ouvre une page web dans le navigateur habituel.
pub fn browse(url: &str) -> Outcome<()> {
    let known = ["https://", "http://"].iter().any(|s| url.starts_with(s));
    if !known || url.chars().any(|c| c.is_control() || c == '"') {
        return Err("Only http and https addresses can be opened.".into());
    }
    let status = Command::new("/usr/bin/open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("macOS could not open it ({e})."))?;
    if status.success() {
        Ok(())
    } else {
        Err("macOS could not open it.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_go_both_ways() {
        let view = View::new(CGRect::new(-2560.0, 100.0, 2560.0, 1440.0));
        assert_eq!(view.image(), (1366, 768));
        for (x, y) in [(0, 0), (683, 384), (1365, 767)] {
            let p = view.screen(x as f64, y as f64).unwrap();
            // Tolérance d'arrondi entre les deux conversions.
            let back = view.inside(p).unwrap();
            assert!((back.0 - x).abs() <= 1 && (back.1 - y).abs() <= 1, "{back:?} vs {x},{y}");
        }
        assert!(view.screen(1400.0, 0.0).is_err());
        assert!(view.inside(CGPoint { x: 5.0, y: 200.0 }).is_none());
    }
}
