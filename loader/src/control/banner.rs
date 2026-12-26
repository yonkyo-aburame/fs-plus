//! Bandeau « L'IA contrôle ton PC » avec un bouton Arrêter, pendant que l'IA agit.
//! Capsule sobre au-dessus des fenêtres, sans voler le focus, invisible dans les captures
//! envoyées à l'IA. Arrêter interrompt la tâche en cours, sans désactiver le contrôle du PC.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;
use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tailles à 96 points par pouce.
const WIDTH: f32 = 344.0;
const HEIGHT: f32 = 64.0;
/// Capsule : gauche, haut, droite, bas.
const PILL: [f32; 4] = [4.0, 4.0, 340.0, 60.0];
/// Bouton Arrêter : gauche, haut, droite, bas.
const BUTTON: [f32; 4] = [228.0, 13.0, 331.0, 51.0];

/// Points par pouce de l'écran, pour situer le bouton au clic.
static DPI: AtomicU32 = AtomicU32::new(96);

pub fn start() {
    std::thread::spawn(|| {
        if let Err(e) = unsafe { run() } {
     crate::log::line(&format!("bandeau du contrôle indisponible : {e}"));
        }
    });
}

fn scale() -> f32 {
    DPI.load(Relaxed) as f32 / 96.0
}

fn on_button(x: i32, y: i32) -> bool {
    let (x, y) = (x as f32 / scale(), y as f32 / scale());
    x >= BUTTON[0] && x < BUTTON[2] && y >= BUTTON[1] && y < BUTTON[3]
}

unsafe fn place(window: HWND) {
    let mut area = RECT::default();
    let _ = SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some(&mut area as *mut _ as *mut c_void),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    );
    let (width, height) = ((WIDTH * scale()) as i32, (HEIGHT * scale()) as i32);
    let x = area.left + (area.right - area.left - width).max(0) / 2;
    let _ = SetWindowPos(
        window,
        Some(HWND_TOPMOST),
        x,
        area.top + 10,
 width,
        height,
        SWP_NOACTIVATE,
    );
}

unsafe extern "system" fn proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_LBUTTONUP => {
     let x = (lparam.0 & 0xFFFF) as i16 as i32;
     let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
     if on_button(x, y) {
         // Arrêt immédiat ; le bandeau se cache au tour suivant.
         super::pause();
  let _ = ShowWindow(window, SW_HIDE);
     }
     LRESULT(0)
        }
        WM_CLOSE => {
     let _ = ShowWindow(window, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}

/// Image 32 bits en mémoire, dans laquelle Windows peut aussi écrire du texte.
unsafe fn surface<'a>(width: i32, height: i32) -> Result<(HDC, &'a mut [u32])> {
    let context = CreateCompatibleDC(None);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
     biSize: size_of::<BITMAPINFOHEADER>() as u32,
     biWidth: width,
     biHeight: -height,
     biPlanes: 1,
            biBitCount: 32,
     ..Default::default()
        },
 ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bitmap = CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    SelectObject(context, bitmap.into());
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (width * height) as usize);
    Ok((context, pixels))
}

/// Écrit un texte en blanc sur noir : la clarté obtenue sert ensuite d'opacité.
unsafe fn write(context: HDC, text: &str, left: f32, middle: f32, size: f32, weight: i32) {
    let s = scale();
    let font = CreateFontW(
        -(size * s).round() as i32,
        0,
        0,
 0,
        weight,
        0,
 0,
        0,
        DEFAULT_CHARSET,
 OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        0,
        w!("Segoe UI"),
    );
    let previous = SelectObject(context, font.into());
    SetBkMode(context, TRANSPARENT);
    SetTextColor(context, COLORREF(0x00FF_FFFF));
    let mut area = RECT {
 left: (left * s) as i32,
 top: ((middle - size) * s) as i32,
        right: (WIDTH * s) as i32,
        bottom: ((middle + size) * s) as i32,
    };
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    DrawTextW(context, &mut wide, &mut area, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    SelectObject(context, previous);
    let _ = DeleteObject(font.into());
}

/// Distance au bord d'un rectangle à coins ronds, négative à l'intérieur.
fn rounded(x: f32, y: f32, area: [f32; 4], radius: f32) -> f32 {
    let dx = (x - (area[0] + area[2]) / 2.0).abs() - (area[2] - area[0]) / 2.0 + radius;
    let dy = (y - (area[1] + area[3]) / 2.0).abs() - (area[3] - area[1]) / 2.0 + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// Pose une couleur sur le point, en couleurs déjà multipliées par l'opacité.
fn over(point: &mut [f32; 4], color: [f32; 3], alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    for i in 0..3 {
        point[i] = color[i] * alpha + point[i] * (1.0 - alpha);
    }
    point[3] = alpha + point[3] * (1.0 - alpha);
}

/// Flou d'une image, ligne par ligne puis colonne par colonne.
fn blur(image: &mut [u32], width: usize, radius: usize) {
    let height = image.len() / width;
    let mut line = vec![0u32; width.max(height)];
    for (count, length, step, next) in [(height, width, 1, width), (width, height, width, 1)] {
        for n in 0..count {
     for i in 0..length {
         line[i] = image[n * next + i * step];
     }
     for i in 0..length {
         let near = &line[i.saturating_sub(radius)..(i + radius + 1).min(length)];
         let [r, g, b] = [16, 8, 0].map(|shift| {
      near.iter().map(|p| (p >> shift) & 0xFF).sum::<u32>() / near.len() as u32
         });
         image[n * next + i * step] = r << 16 | g << 8 | b;
     }
        }
    }
}

/// Capsule de verre : le fond flouté, dévié près du bord et assombri, texte et bouton blancs.
fn draw(pixels: &mut [u32], text: &[u32], behind: &[u32], width: i32, hover: bool) {
    let s = scale();
    let height = behind.len() as i32 / width;
    // Couverture d'une forme à partir de sa distance, pour des bords lisses.
    let inside = |distance: f32| (0.5 - distance * s).clamp(0.0, 1.0);
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let x = ((i as i32 % width) as f32 + 0.5) / s;
        let y = ((i as i32 / width) as f32 + 0.5) / s;
        let mut point = [0.0f32; 4];

        let body = rounded(x, y, PILL, 28.0);
 // Direction du bord le plus proche, et réfraction qui diminue vers le centre.
        let nx = rounded(x + 1.0, y, PILL, 28.0) - rounded(x - 1.0, y, PILL, 28.0);
        let ny = rounded(x, y + 1.0, PILL, 28.0) - rounded(x, y - 1.0, PILL, 28.0);
        let bend = (1.0 + body / 16.0).clamp(0.0, 1.0).powi(2) * 9.0;
 let sx = (((x - nx * bend) * s) as i32).clamp(0, width - 1);
 let sy = (((y - ny * bend) * s) as i32).clamp(0, height - 1);
 let seen = behind[(sy * width + sx) as usize];
 let glass = [16, 8, 0].map(|shift| ((seen >> shift) & 0xFF) as f32 * 0.36 + 13.0);        over(&mut point, glass, inside(body));
        // Reflet sur le bord, plus vif en haut.
 let shine = 0.16 + 0.34 * (-ny / 2.0).max(0.0);
 over(&mut point, [255.0; 3], inside((body + 0.6).abs() - 0.6) * shine);

        let face = if hover { [212.0, 212.0, 216.0] } else { [255.0; 3] };
        over(&mut point, face, inside(rounded(x, y, BUTTON, 19.0)));
        let square = rounded(x, y, [244.0, 26.0, 256.0, 38.0], 3.0);
        over(&mut point, [24.0, 24.0, 27.0], inside(square));

        let ink = ((text[i] >> 8) & 0xFF) as f32 / 255.0;
 let color = if x >= BUTTON[0] {
     [24.0, 24.0, 27.0]
        } else if y < 33.0 {
     [255.0; 3]
        } else {
     [218.0, 218.0, 224.0]
        };
        over(&mut point, color, ink);

        let [r, g, b, a] = point;
        *pixel = ((a * 255.0) as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32;
    }
}

unsafe fn update(window: HWND, context: HDC, width: i32, height: i32) -> Result<()> {
    let size = SIZE {
        cx: width,
 cy: height,
    };
    let blend = BLENDFUNCTION {
 BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    UpdateLayeredWindow(
        window,
        None,
 None,
 Some(&size),
        Some(context),
        Some(&POINT::default()),
        COLORREF(0),
        Some(&blend),
 ULW_ALPHA,
    )
}

unsafe fn run() -> Result<()> {
    // Vrais pixels, sur ce fil seulement.
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let instance = GetModuleHandleW(None)?.into();
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: w!("FsPlusBanner"),
 ..Default::default()
    };
    let _ = RegisterClassW(&class);
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
 w!("FsPlusBanner"),
        w!("FS Plus"),
 WS_POPUP,
        0,
        0,
        WIDTH as i32,
        HEIGHT as i32,
 None,
 None,
        Some(instance),
        None,
    )?;
    // Hors des captures envoyées à l'IA, comme le curseur de l'IA.
    // Sans cette exclusion, le verre se verrait lui-même : le fond reste alors noir.
    let excluded = SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE).is_ok();
    DPI.store(GetDpiForWindow(window).max(96), Relaxed);

    let (width, height) = ((WIDTH * scale()) as i32, (HEIGHT * scale()) as i32);
    let (context, pixels) = surface(width, height)?;
    let (mask, text) = surface(width, height)?;
    write(mask, "L'IA contrôle ton PC", 26.0, 23.0, 15.0, 600);
    write(mask, "Échap deux fois pour arrêter", 26.0, 42.0, 12.0, 400);
    write(mask, "Arrêter", 264.0, 31.0, 14.0, 600);
    let _ = GdiFlush();

    let (copy, behind) = surface(width, height)?;
    let mut blurred = vec![0u32; behind.len()];
    // Fond et survol déjà dessinés, tant que le bandeau est affiché.
    let mut last = vec![0u32; behind.len()];
    let mut drawn = None;
    loop {
 let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
 }
        if super::allowed().is_ok() && super::ring::active() {
     let mut mouse = POINT::default();
     let mut area = RECT::default();
     let hover = GetCursorPos(&mut mouse).is_ok()
         && GetWindowRect(window, &mut area).is_ok()
  && on_button(mouse.x - area.left, mouse.y - area.top);
            if drawn.is_none() {
  place(window);
         let _ = GetWindowRect(window, &mut area);
     }
            if excluded {
  let screen = GetDC(None);
         let _ = BitBlt(copy, 0, 0, width, height, Some(screen), area.left, area.top, SRCCOPY);
  ReleaseDC(None, screen);
  let _ = GdiFlush();
     }
     // Redessiné seulement si le fond ou le survol a changé.
     if drawn != Some(hover) || last[..] != behind[..] {
  last.copy_from_slice(behind);
         blurred.copy_from_slice(behind);
         blur(&mut blurred, width as usize, (5.0 * scale()) as usize);
  draw(pixels, text, &blurred, width, hover);
         update(window, context, width, height)?;
         if drawn.is_none() {
      let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
      let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
  }
  drawn = Some(hover);
            }
        } else if drawn.is_some() {
     let _ = ShowWindow(window, SW_HIDE);
     drawn = None;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}
