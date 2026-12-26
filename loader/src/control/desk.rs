//! Ce que l'IA voit : captures d'écran, fenêtres ouvertes, lancement des applications.

use super::Outcome;
use std::ffi::c_void;
use std::sync::Mutex;
use windows::core::{s, w, Result, BOOL, HSTRING, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Plus grand côté des captures : lisible, sans ralentir la conversation.
const MAX_SIDE: f64 = 1366.0;

/// Écran montré par la dernière capture. Les coordonnées de l'IA sont celles de cette image.
#[derive(Clone, Copy, PartialEq)]
pub struct View {
    area: RECT,
    scale: f64,
    /// Fenêtre capturée seule, ou 0 pour un écran entier.
    window: isize,
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);

impl View {
    fn new(area: RECT) -> Self {
        let side = (area.right - area.left).max(area.bottom - area.top) as f64;
        Self {
            area,
            scale: (MAX_SIDE / side).min(1.0),
            window: 0,
        }
    }

    pub fn image(&self) -> (u32, u32) {
        let size = |n: i32| ((n as f64 * self.scale).round() as u32).max(1);
        (
            size(self.area.right - self.area.left),
            size(self.area.bottom - self.area.top),
        )
    }

    /// Point de l'image vers point de l'écran.
    pub fn screen(&self, x: f64, y: f64) -> Outcome<POINT> {
        let (w, h) = self.image();
        if !(0.0..=w as f64).contains(&x) || !(0.0..=h as f64).contains(&y) {
            return Err(format!(
                "({x}, {y}) is outside the screenshot, which is {w}x{h}."
            ));
        }
        let place = |n: f64, from: i32, to: i32| {
            (from + ((n + 0.5) / self.scale) as i32).clamp(from, to - 1)
        };
        Ok(POINT {
            x: place(x, self.area.left, self.area.right),
            y: place(y, self.area.top, self.area.bottom),
        })
    }

    /// Après la capture d'une seule fenêtre, le point doit encore être sur elle : une autre peut
    /// la recouvrir sans que l'image le montre.
    pub fn reach(&self, p: POINT) -> Outcome<()> {
        if self.window == 0 {
            return Ok(());
        }
        let window = HWND(self.window as *mut c_void);
        if window_rect(window).ok() != Some(self.area) {
            return Err("The captured window moved or closed: use a new screenshot.".into());
        }
        let on_it = unsafe {
            let under = WindowFromPoint(p);
            GetAncestor(under, GA_ROOT) == window || GetAncestor(under, GA_ROOTOWNER) == window
        };
        if on_it {
            Ok(())
        } else {
            Err("Another window covers this point of the captured window. Bring it to the front with fsplus focus, then use a new screenshot.".into())
        }
    }

    /// Point de l'écran vers point de l'image, s'il y est.
    pub fn inside(&self, p: POINT) -> Option<(i32, i32)> {
        let a = &self.area;
        let seen = p.x >= a.left && p.x < a.right && p.y >= a.top && p.y < a.bottom;
        let place = |n: i32| (n as f64 * self.scale) as i32;
        seen.then(|| (place(p.x - a.left), place(p.y - a.top)))
    }
}

/// Écran de la dernière capture.
pub fn view() -> Outcome<View> {
    VIEW.lock()
        .ok()
        .and_then(|v| *v)
        .ok_or_else(|| "Call screenshot first: coordinates are those of its image.".into())
}

unsafe extern "system" fn monitor(_: HMONITOR, _: HDC, area: *mut RECT, list: LPARAM) -> BOOL {
    (*(list.0 as *mut Vec<RECT>)).push(*area);
    true.into()
}

/// Écrans, le principal en premier, puis de gauche à droite.
pub fn screens() -> Vec<RECT> {
    let mut list: Vec<RECT> = Vec::new();
    unsafe {
        let data = LPARAM(&mut list as *mut _ as isize);
        let _ = EnumDisplayMonitors(None, None, Some(monitor), data);
    }
    list.sort_by_key(|r| ((r.left, r.top) != (0, 0), r.left, r.top));
    list
}

/// Choisit l'écran à montrer et en fait le repère des coordonnées suivantes.
pub fn aim(screen: Option<usize>) -> Outcome<View> {
    let view = look(screen)?;
    keep(view);
    Ok(view)
}

/// Les coordonnées suivantes sont celles de cette vue.
fn keep(view: View) {
    *VIEW.lock().unwrap_or_else(|e| e.into_inner()) = Some(view);
}

/// Écran demandé, sinon celui de la fenêtre active, sans changer le repère.
pub fn look(screen: Option<usize>) -> Outcome<View> {
    let list = screens();
    let area = match screen {
        Some(n) => *list
            .get(n.wrapping_sub(1))
            .ok_or_else(|| format!("There are {} screens, numbered from 1.", list.len()))?,
        None => unsafe {
            let near = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(near, &mut info).as_bool() {
                return Err("No screen available.".into());
            }
            info.rcMonitor
        },
    };
    Ok(View::new(area))
}

/// Capture JPEG de l'écran choisi.
pub fn picture(view: &View) -> Outcome<Vec<u8>> {
    let pixels = unsafe { pixels(&view.area) }
        .map_err(|e| format!("The screen cannot be captured now, it may be locked ({e})."))?;
    unsafe { encode(view, &pixels) }.map_err(|e| format!("Screenshot failed ({e})."))
}

unsafe fn pixels(area: &RECT) -> Result<Vec<u8>> {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let screen = GetDC(None);
    let context = CreateCompatibleDC(Some(screen));
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let result = CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        .and_then(|bitmap| {
            let before = SelectObject(context, bitmap.into());
            let mode = SRCCOPY | CAPTUREBLT;
            let copied = BitBlt(context, 0, 0, w, h, Some(screen), area.left, area.top, mode);
            cursor(context, area);
            let _ = GdiFlush();
            let bytes = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            let bytes = bytes.to_vec();
            SelectObject(context, before);
            let _ = DeleteObject(bitmap.into());
            copied.map(|_| bytes)
        });
    let _ = DeleteDC(context);
    ReleaseDC(None, screen);
    result
}

/// Dessine la souris, absente des captures de Windows.
unsafe fn cursor(context: HDC, area: &RECT) {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if GetCursorInfo(&mut info).is_err() || info.flags != CURSOR_SHOWING {
        return;
    }
    // Souris masquée : la capture garde la flèche, pour que l'IA sache où elle est.
    let shape = super::ring::saved_arrow().unwrap_or(info.hCursor.into());
    let mut icon = ICONINFO::default();
    if GetIconInfo(shape, &mut icon).is_err() {
        return;
    }
    let x = info.ptScreenPos.x - area.left - icon.xHotspot as i32;
    let y = info.ptScreenPos.y - area.top - icon.yHotspot as i32;
    let _ = DrawIconEx(context, x, y, shape, 0, 0, 0, None, DI_NORMAL);
    let _ = DeleteObject(icon.hbmMask.into());
    let _ = DeleteObject(icon.hbmColor.into());
}

unsafe fn encode(view: &View, pixels: &[u8]) -> Result<Vec<u8>> {
    let w = (view.area.right - view.area.left) as u32;
    let h = (view.area.bottom - view.area.top) as u32;
    let (sw, sh) = view.image();
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL)?;
    let source = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGR, w * 4, pixels)?;
    let scaler = wic.CreateBitmapScaler()?;
    scaler.Initialize(&source, sw, sh, WICBitmapInterpolationModeFant)?;
    let format = wic.CreateFormatConverter()?;
    format.Initialize(
        &scaler,
        &GUID_WICPixelFormat24bppBGR,
        WICBitmapDitherTypeNone,
        None,
        0.0,
        WICBitmapPaletteTypeCustom,
    )?;
    let stream = SHCreateMemStream(None).ok_or(E_OUTOFMEMORY)?;
    let encoder = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
    encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
    let (mut frame, mut options): (Option<IWICBitmapFrameEncode>, Option<IPropertyBag2>) =
        (None, None);
    encoder.CreateNewFrame(&mut frame, &mut options)?;
    let (frame, options) = (frame.ok_or(E_FAIL)?, options.ok_or(E_FAIL)?);
    let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
    let quality = PROPBAG2 {
        pstrName: PWSTR(name.as_mut_ptr()),
        ..Default::default()
    };
    options.Write(1, &quality, &VARIANT::from(0.75f32))?;
    frame.Initialize(&options)?;
    frame.WriteSource(&format, std::ptr::null())?;
    frame.Commit()?;
    encoder.Commit()?;
    let mut info = STATSTG::default();
    stream.Stat(&mut info, STATFLAG_NONAME)?;
    let mut bytes = vec![0u8; info.cbSize as usize];
    stream.Seek(0, STREAM_SEEK_SET, None)?;
    let mut read = 0;
    stream
        .Read(
            bytes.as_mut_ptr() as *mut _,
            bytes.len() as u32,
            Some(&mut read),
        )
        .ok()?;
    bytes.truncate(read as usize);
    Ok(bytes)
}

/// Rectangle d'une fenêtre à l'écran, en pixels physiques.
fn window_rect(window: HWND) -> Result<RECT> {
    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(window, &mut rect)?;
        Ok(rect)
    }
}

/// Contenu d'une fenêtre dessiné dans un bitmap par Windows, sans passer par l'écran.
unsafe fn print_window(window: HWND, context: HDC, flags: u32) -> bool {
    type Fn = unsafe extern "system" fn(HWND, HDC, u32) -> BOOL;
    let Ok(module) = GetModuleHandleW(w!("user32.dll")) else {
        return false;
    };
    let Some(addr) = GetProcAddress(module, s!("PrintWindow")) else {
        return false;
    };
    let call: Fn = std::mem::transmute(addr);
    call(window, context, flags).as_bool()
}

unsafe fn window_pixels(window: HWND, area: &RECT) -> Option<Vec<u8>> {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let screen = GetDC(None);
    let context = CreateCompatibleDC(Some(screen));
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let result = CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        .ok()
        .and_then(|bitmap| {
            let before = SelectObject(context, bitmap.into());
            // PW_RENDERFULLCONTENT (2) : marche pour les applications modernes. PrintWindow
            // n'est pas dans les fonctions Windows déjà compilées : on la demande à user32.
            let drawn = print_window(window, context, 2);
            let _ = GdiFlush();
            let bytes = if drawn && !bits.is_null() {
                Some(std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec())
            } else {
                None
            };
            SelectObject(context, before);
            let _ = DeleteObject(bitmap.into());
            bytes
        });
    let _ = DeleteDC(context);
    ReleaseDC(None, screen);
    result
}

/// Capture JPEG d'une seule fenêtre, choisie par une partie de son titre.
/// La vue mémorisée devient celle de cette fenêtre : les coordonnées suivantes
/// sont celles de son image, comme pour une capture d'écran.
pub fn window_picture(needle: &str) -> Outcome<(Vec<u8>, String)> {
    let wanted = needle.trim();
    if wanted.is_empty() {
        return Err("Give part of the window title. See: fsplus help".into());
    }
    let lower = wanted.to_lowercase();
    let list = windows();
    // De la plus proche du premier plan à la plus lointaine ; une fenêtre réduite en dernier.
    let mut found: Option<(HWND, String)> = None;
    for (window, name) in &list {
        if name.to_lowercase().contains(&lower) {
            let minimized = unsafe { IsIconic(*window).as_bool() };
            if !minimized {
                found = Some((*window, name.clone()));
                break;
            }
            if found.is_none() {
                found = Some((*window, name.clone()));
            }
        }
    }
    let Some((window, name)) = found else {
        let names: Vec<String> = list
            .iter()
            .take(12)
            .map(|(_, title)| format!("\"{}\"", title.chars().take(60).collect::<String>()))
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
    let area = window_rect(window).map_err(|e| format!("The window cannot be located ({e})."))?;
    if area.right - area.left < 8 || area.bottom - area.top < 8 {
        return Err(format!("The window \"{name}\" is too small to capture."));
    }
    let drawn = unsafe { window_pixels(window, &area) };
    let pixels = match drawn {
        Some(bytes) if bytes.iter().any(|&b| b != 0) => bytes,
        // Repli : la fenêtre est à l'écran, on découpe la capture de l'écran sur ses bornes.
        _ => unsafe { pixels(&area) }
            .map_err(|e| format!("The window \"{name}\" cannot be captured now ({e})."))?,
    };
    let view = View {
        window: window.0 as isize,
        ..View::new(area)
    };
    keep(view);
    let picture =
        unsafe { encode(&view, &pixels) }.map_err(|e| format!("Screenshot failed ({e})."))?;
    Ok((picture, name))
}

pub fn title(window: HWND) -> String {
    let mut text = [0u16; 200];
    let n = unsafe { GetWindowTextW(window, &mut text) } as usize;
    String::from_utf16_lossy(&text[..n])
}

pub fn class(window: HWND) -> String {
    let mut text = [0u16; 100];
    let n = unsafe { GetClassNameW(window, &mut text) } as usize;
    String::from_utf16_lossy(&text[..n])
}

/// Nom du programme de la fenêtre, sans `.exe`, en minuscules.
pub fn program(window: HWND) -> String {
    let mut id = 0;
    let mut path = [0u16; 600];
    let mut n = path.len() as u32;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut id));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else {
            return String::new();
        };
        let text = PWSTR(path.as_mut_ptr());
        let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, text, &mut n);
        let _ = CloseHandle(process);
        if found.is_err() {
            return String::new();
        }
    }
    let path = String::from_utf16_lossy(&path[..n as usize]).to_lowercase();
    let name = path.rsplit('\\').next().unwrap_or_default();
    name.trim_end_matches(".exe").to_owned()
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    (*(list.0 as *mut Vec<HWND>)).push(window);
    true.into()
}

/// Fenêtres d'applications, de la plus proche à la plus lointaine.
pub fn windows() -> Vec<(HWND, String)> {
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut _ as isize));
        all.into_iter()
            .filter(|&w| {
                let mut cloaked = 0u32;
                let data = &mut cloaked as *mut _ as *mut _;
                let _ = DwmGetWindowAttribute(w, DWMWA_CLOAKED, data, 4);
                let style = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
                IsWindowVisible(w).as_bool()
                    && cloaked == 0
                    && !style.contains(WS_EX_TOOLWINDOW)
                    && !["Progman", "WorkerW"].contains(&class(w).as_str())
            })
            .map(|w| (w, title(w)))
            .filter(|(_, title)| !title.is_empty())
            .collect()
    }
}

/// Applications du menu Démarrer : nom affiché et identifiant.
fn applications() -> Result<Vec<(String, String)>> {
    let mut list = Vec::new();
    unsafe {
        let text = |item: &IShellItem, kind| -> Result<String> {
            let name = item.GetDisplayName(kind)?;
            let text = name.to_string();
            CoTaskMemFree(Some(name.0 as *const _));
            Ok(text?)
        };
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            let _ = items.Next(&mut next, None);
            let [Some(item)] = next else {
                return Ok(list);
            };
            if let (Ok(name), Ok(id)) = (
                text(&item, SIGDN_NORMALDISPLAY),
                text(&item, SIGDN_PARENTRELATIVEPARSING),
            ) {
                list.push((name, id));
            }
        }
    }
}

/// Noms français et anglais des applications de Windows les plus demandées.
const SAME: [(&str, &str); 9] = [
    ("notepad", "bloc-notes"),
    ("calculator", "calculatrice"),
    ("file explorer", "explorateur de fichiers"),
    ("explorer", "explorateur de fichiers"),
    ("settings", "paramètres"),
    ("snipping tool", "outil capture d'écran"),
    ("clock", "horloge"),
    ("camera", "caméra"),
    ("edge", "microsoft edge"),
];

/// Lance une application du menu Démarrer. Renvoie son nom exact.
pub fn open(name: &str) -> Outcome<String> {
    let wanted = name.trim().trim_end_matches(".exe").to_lowercase();
    if wanted.is_empty() {
        return Err("Give the name of the app.".into());
    }
    let list = applications().map_err(|e| format!("The Start menu cannot be read ({e})."))?;
    let other = SAME.iter().find_map(|&(a, b)| match wanted.as_str() {
        w if w == a => Some(b),
        w if w == b => Some(a),
        _ => None,
    });
    let find = |test: &dyn Fn(&str) -> bool| list.iter().find(|(n, _)| test(&n.to_lowercase()));
    let found = find(&|n| n == wanted || Some(n) == other)
        .or_else(|| find(&|n| n.starts_with(&wanted)))
        .or_else(|| find(&|n| n.contains(&wanted)));
    let Some((name, id)) = found else {
        let mut names: Vec<&str> = list.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        names.truncate(120);
        let names = names.join(", ");
        return Err(format!("No app is called \"{name}\". Installed: {names}"));
    };
    launch(&format!("shell:AppsFolder\\{id}"))?;
    Ok(name.clone())
}

/// Ouvre une page web dans le navigateur habituel.
pub fn browse(url: &str) -> Outcome<()> {
    let known = ["https://", "http://"].iter().any(|s| url.starts_with(s));
    if !known || url.chars().any(|c| c.is_control() || c == '"') {
        return Err("Only http and https addresses can be opened.".into());
    }
    launch(url)
}

fn launch(target: &str) -> Outcome<()> {
    let target = HSTRING::from(target);
    let code = unsafe { ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL) };
    if code.0 as usize > 32 {
        Ok(())
    } else {
        Err("Windows could not open it.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_go_both_ways() {
        let view = View::new(RECT {
            left: -2560,
            top: 100,
            right: 0,
            bottom: 1540,
        });
        assert_eq!(view.image(), (1366, 768));
        for (x, y) in [(0, 0), (683, 384), (1365, 767)] {
            let p = view.screen(x as f64, y as f64).unwrap();
            assert_eq!(view.inside(p), Some((x, y)));
        }
        assert!(view.screen(1400.0, 0.0).is_err());
        assert!(view.inside(POINT { x: 5, y: 200 }).is_none());
    }
}
