//! Bandeau « L'IA contrôle ton PC » avec un bouton Arrêter, pendant que l'IA agit.
//! Petite pilule sombre dessinée en douceur (coins arrondis, ombre, texte lissé) au-dessus des
//! fenêtres, sans voler le focus, invisible dans les captures envoyées à l'IA.
//! Un clic sur Arrêter interrompt la tâche en cours, sans désactiver le contrôle du PC.

use std::cell::RefCell;
use std::time::Duration;
use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Dimensions en pixels logiques (96 ppp), multipliées par l'échelle de l'écran.
const PILL_W: f32 = 420.0;
const PILL_H: f32 = 56.0;
const PILL_R: f32 = PILL_H / 2.0;
/// Marge autour de la pilule : place pour l'ombre portée.
const PAD: f32 = 16.0;
const PAD_BOTTOM: f32 = 22.0;
const PILL_X: f32 = PAD;
const PILL_Y: f32 = PAD;
const BUTTON_W: f32 = 88.0;
const BUTTON_H: f32 = 34.0;
const BUTTON_PAD: f32 = 12.0;

#[derive(Clone, Copy)]
struct Area {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Area {
    fn w(&self) -> f32 {
        self.x1 - self.x0
    }

    fn h(&self) -> f32 {
        self.y1 - self.y0
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

/// Tout est calculé en pixels réels de l'écran pour un rendu net à 100, 125 ou 150 %.
#[derive(Clone, Copy)]
struct Layout {
    scale: f32,
    w: i32,
    h: i32,
    pill: Area,
    badge: (f32, f32, f32),
    title_box: (i32, i32, i32, i32),
    sub_box: (i32, i32, i32, i32),
    button: Area,
    button_box: (i32, i32, i32, i32),
}

impl Layout {
    fn new(scale: f32) -> Self {
        let s = scale.max(0.5);
        let pill = Area {
            x0: PILL_X * s,
            y0: PILL_Y * s,
            x1: (PILL_X + PILL_W) * s,
            y1: (PILL_Y + PILL_H) * s,
        };
        let button = Area {
            x1: pill.x1 - BUTTON_PAD * s,
            x0: pill.x1 - BUTTON_PAD * s - BUTTON_W * s,
            y0: pill.y0 + (PILL_H - BUTTON_H) * 0.5 * s,
            y1: pill.y0 + (PILL_H + BUTTON_H) * 0.5 * s,
        };
        let box_of = |x: f32, y: f32, w: f32, h: f32| {
            (
                (x * s).round() as i32,
                (y * s).round() as i32,
                (w * s).round().max(1.0) as i32,
                (h * s).round().max(1.0) as i32,
            )
        };
        let text_x = PILL_X + 14.0 + 28.0 + 11.0;
        Layout {
            scale: s,
            w: ((PILL_W + 2.0 * PAD) * s).round() as i32,
            h: ((PILL_H + PAD + PAD_BOTTOM) * s).round() as i32,
            pill,
            badge: (
                pill.x0 + 14.0 * s + 14.0 * s,
                pill.y0 + PILL_H * 0.5 * s,
                14.0 * s,
            ),
            title_box: box_of(text_x, PILL_Y + 8.0, 250.0, 24.0),
            sub_box: box_of(text_x, PILL_Y + 30.0, 250.0, 20.0),
            button,
            button_box: box_of(
                button.x0 / s,
                button.y0 / s,
                BUTTON_W,
                BUTTON_H,
            ),
        }
    }

    fn hit_button(&self, x: i32, y: i32) -> bool {
        self.button.contains(x as f32, y as f32)
    }
}

/// Texte dessiné une fois par GDI sur fond noir, puis lu comme masque de couverture.
/// Le lissage gris donne un texte net, sans bavure de couleur, sur le calque transparent.
struct Mask {
    w: i32,
    h: i32,
    alpha: Vec<u8>,
}

unsafe fn text_mask(
    text: &str,
    size: f32,
    weight: i32,
    w: i32,
    h: i32,
    centered: bool,
) -> Mask {
    let mut alpha = vec![0u8; (w * h) as usize];
    let dc = CreateCompatibleDC(None);
    if dc.is_invalid() {
        return Mask { w, h, alpha };
    }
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
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(dc);
        return Mask { w, h, alpha };
    };
    let old = SelectObject(dc, bitmap.into());
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let font = CreateFontW(
        -(size.round().max(1.0) as i32),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_TT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        0,
        windows::core::PCWSTR(face.as_ptr()),
    );
    let old_font = SelectObject(dc, font.into());
    let _ = SetBkMode(dc, TRANSPARENT);
    let _ = SetTextColor(dc, COLORREF(0x00FF_FFFF));
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    let mut flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    if centered {
        flags |= DT_CENTER;
    }
    DrawTextW(dc, &mut wide, &mut rect, flags);
    if !bits.is_null() {
        let pixels = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
        for (i, p) in pixels.iter().enumerate() {
            let r = ((p >> 16) & 0xff) as u8;
            let g = ((p >> 8) & 0xff) as u8;
            let b = (p & 0xff) as u8;
            alpha[i] = r.max(g).max(b);
        }
    }
    SelectObject(dc, old_font);
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
    Mask { w, h, alpha }
}

struct Texts {
    title: Mask,
    sub: Mask,
    button: Mask,
}

impl Texts {
    unsafe fn build(layout: &Layout) -> Self {
        let s = layout.scale;
        let (_, _, tw, th) = layout.title_box;
        let (_, _, sw, sh) = layout.sub_box;
        let (_, _, bw, bh) = layout.button_box;
        Texts {
            title: text_mask(
                "L'IA contrôle ton PC",
                13.5 * s,
                600,
                tw,
                th,
                false,
            ),
            sub: text_mask("Échap deux fois pour arrêter", 11.0 * s, 400, sw, sh, false),
            button: text_mask("Arrêter", 13.0 * s, 600, bw, bh, true),
        }
    }
}

#[inline]
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance signée à un rectangle arrondi (négative à l'intérieur).
fn sd_round_rect(px: f32, py: f32, a: &Area, radius: f32) -> f32 {
    let cx = (a.x0 + a.x1) * 0.5;
    let cy = (a.y0 + a.y1) * 0.5;
    let hx = a.w() * 0.5 - radius;
    let hy = a.h() * 0.5 - radius;
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs() - hy;
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    outside + dx.max(dy).min(0.0) - radius
}

#[inline]
fn cov(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

#[inline]
fn over(buf: &mut [u32], i: usize, r: f32, g: f32, b: f32, a: f32) {
    if a <= 0.001 {
        return;
    }
    let a = a.min(1.0);
    let d = buf[i];
    let da = ((d >> 24) & 0xff) as f32 / 255.0;
    let dr = ((d >> 16) & 0xff) as f32;
    let dg = ((d >> 8) & 0xff) as f32;
    let db = (d & 0xff) as f32;
    let inv = 1.0 - a;
    let out_a = a + da * inv;
    let out_r = r * a + dr * inv;
    let out_g = g * a + dg * inv;
    let out_b = b * a + db * inv;
    buf[i] = ((out_a * 255.0).round().clamp(0.0, 255.0) as u32) << 24
        | ((out_r).round().clamp(0.0, 255.0) as u32) << 16
        | ((out_g).round().clamp(0.0, 255.0) as u32) << 8
        | ((out_b).round().clamp(0.0, 255.0) as u32);
}

#[allow(clippy::too_many_arguments)]
fn draw_mask(
    buf: &mut [u32],
    win_w: i32,
    win_h: i32,
    mask: &Mask,
    x: i32,
    y: i32,
    color: (f32, f32, f32),
    alpha: f32,
) {
    for my in 0..mask.h {
        let py = y + my;
        if py < 0 || py >= win_h {
            continue;
        }
        for mx in 0..mask.w {
            let px = x + mx;
            if px < 0 || px >= win_w {
                continue;
            }
            let c = mask.alpha[(my * mask.w + mx) as usize] as f32 / 255.0;
            if c > 0.002 {
                over(
                    buf,
                    (py * win_w + px) as usize,
                    color.0,
                    color.1,
                    color.2,
                    c * alpha,
                );
            }
        }
    }
}

/// Dessine la pilule entière dans un tampon de pixels prémultipliés (0xAARRGGBB).
fn render(layout: &Layout, texts: &Texts, hover: bool, pressed: bool) -> Vec<u32> {
    let w = layout.w;
    let h = layout.h;
    let s = layout.scale;
    let mut buf = vec![0u32; (w * h) as usize];
    let pill = layout.pill;
    let rad = PILL_R * s;

    // Ombre douce sous la pilule.
    let shadow_area = Area {
        y0: pill.y0 + 3.0 * s,
        y1: pill.y1 + 3.0 * s,
        ..pill
    };
    let sigma = 7.0 * s;
    for py in 0..h {
        let y = py as f32 + 0.5;
        if y < shadow_area.y0 - sigma * 2.4 || y > shadow_area.y1 + sigma * 2.4 {
            continue;
        }
        for px in 0..w {
            let x = px as f32 + 0.5;
            let d = sd_round_rect(x, y, &shadow_area, rad);
            let a = 0.44 * smooth(0.5 - d / (sigma * 2.4));
            over(&mut buf, (py * w + px) as usize, 0.0, 0.0, 0.0, a);
        }
    }

    // Fond de la pilule : dégradé vertical sombre, légèrement translucide.
    for py in 0..h {
        let y = py as f32 + 0.5;
        if y < pill.y0 - 1.0 || y > pill.y1 + 1.0 {
            continue;
        }
        let t = ((y - pill.y0) / pill.h()).clamp(0.0, 1.0);
        let r = 37.0 + (25.0 - 37.0) * t;
        let g = 37.0 + (25.0 - 37.0) * t;
        let b = 42.0 + (28.0 - 42.0) * t;
        for px in 0..w {
            let x = px as f32 + 0.5;
            let c = cov(sd_round_rect(x, y, &pill, rad));
            if c <= 0.0 {
                continue;
            }
            let i = (py * w + px) as usize;
            over(&mut buf, i, r, g, b, c * 0.97);
            // Reflet discret sur le haut.
            let gloss = (1.0 - ((y - pill.y0) / (pill.h() * 0.55))).clamp(0.0, 1.0);
            over(&mut buf, i, 255.0, 255.0, 255.0, c * gloss * 0.05);
        }
    }

    // Liseré clair de 1 px.
    let thickness = 1.0 * s;
    for py in 0..h {
        let y = py as f32 + 0.5;
        if y < pill.y0 - 1.0 || y > pill.y1 + 1.0 {
            continue;
        }
        for px in 0..w {
            let x = px as f32 + 0.5;
            let d = sd_round_rect(x, y, &pill, rad);
            let band = (thickness * 0.5 + 0.5 - (d + thickness * 0.5).abs()).clamp(0.0, 1.0);
            if band > 0.0 {
                over(
                    &mut buf,
                    (py * w + px) as usize,
                    255.0,
                    255.0,
                    255.0,
                    band * cov(d) * 0.16,
                );
            }
        }
    }

    // Pastille bleue à gauche : halo, disque en dégradé, petit œil blanc.
    let (bx, by, br) = layout.badge;
    let reach = br * 1.6 + 10.0 * s;
    for py in 0..h {
        let y = py as f32 + 0.5;
        if (y - by).abs() > reach {
            continue;
        }
        for px in 0..w {
            let x = px as f32 + 0.5;
            if (x - bx).abs() > reach {
                continue;
            }
            let dist = (x - bx).hypot(y - by);
            let i = (py * w + px) as usize;
            // Halo bleu très doux autour de la pastille.
            let halo = (1.0 - (dist - br) / (9.0 * s)).clamp(0.0, 1.0);
            if halo > 0.0 {
                over(
                    &mut buf,
                    i,
                    59.0,
                    130.0,
                    246.0,
                    halo * halo * 0.30 * cov(dist - (br + 9.0 * s)),
                );
            }
            let c = cov(dist - br);
            if c > 0.0 {
                let t = ((y - (by - br)) / (br * 2.0)).clamp(0.0, 1.0);
                let r = 84.0 + (37.0 - 84.0) * t;
                let g = 148.0 + (99.0 - 148.0) * t;
                let b = 250.0 + (235.0 - 250.0) * t;
                over(&mut buf, i, r, g, b, c);
                let band = (0.5 * s + 0.5 - (dist - (br - 0.5 * s)).abs()).clamp(0.0, 1.0);
                over(&mut buf, i, 255.0, 255.0, 255.0, band * c * 0.22);
            }
        }
    }
    // Œil : ovale blanc, pupille bleue, reflet.
    let eye_a = 7.4 * s;
    let eye_b = 4.8 * s;
    let er = eye_a * 1.4;
    for py in 0..h {
        let y = py as f32 + 0.5;
        let dy = y - by;
        if dy.abs() > er + 2.0 {
            continue;
        }
        for px in 0..w {
            let x = px as f32 + 0.5;
            let dx = x - bx;
            if dx.abs() > er + 2.0 {
                continue;
            }
            let i = (py * w + px) as usize;
            let ed = ((dx / eye_a).powi(2) + (dy / eye_b).powi(2)).sqrt() * eye_b.min(eye_a) - eye_b.min(eye_a);
            let eye = cov(ed);
            if eye > 0.0 {
                over(&mut buf, i, 255.0, 255.0, 255.0, eye * 0.97);
                let pupil = cov(dx.hypot(dy) - 2.55 * s);
                if pupil > 0.0 {
                    // Pupille : bleu profond, légèrement dégradé.
                    let t = ((dy + 2.55 * s) / (5.1 * s)).clamp(0.0, 1.0);
                    over(
                        &mut buf,
                        i,
                        29.0 - 4.0 * t,
                        78.0 - 10.0 * t,
                        216.0 - 14.0 * t,
                        pupil * eye,
                    );
                }
                let glint = cov((dx + 0.95 * s).hypot(dy + 0.95 * s) - 0.85 * s);
                if glint > 0.0 {
                    over(&mut buf, i, 255.0, 255.0, 255.0, glint * eye * 0.92);
                }
            }
        }
    }

    // Textes de gauche.
    let (tx, ty, _, _) = layout.title_box;
    let (sx, sy, _, _) = layout.sub_box;
    draw_mask(
        &mut buf,
        w,
        h,
        &texts.title,
        tx,
        ty,
        (245.0, 245.0, 247.0),
        1.0,
    );
    draw_mask(
        &mut buf,
        w,
        h,
        &texts.sub,
        sx,
        sy,
        (161.0, 161.0, 170.0),
        1.0,
    );

    // Bouton Arrêter : ombre/lueur, pilule, texte.
    let button = layout.button;
    let b_rad = button.h() * 0.5;
    let (fill, ink) = if pressed {
        ((37.0, 99.0, 235.0), (255.0, 255.0, 255.0))
    } else if hover {
        ((59.0, 130.0, 246.0), (255.0, 255.0, 255.0))
    } else {
        ((255.0, 255.0, 255.0), (17.0, 17.0, 19.0))
    };
    if hover || pressed {
        // Légère lueur bleue autour du bouton.
        let grow = 2.5 * s;
        let glow_area = Area {
            x0: button.x0 - grow,
            y0: button.y0 - grow,
            x1: button.x1 + grow,
            y1: button.y1 + grow,
        };
        let gs = 5.0 * s;
        for py in 0..h {
            let y = py as f32 + 0.5;
            if y < button.y0 - grow - gs * 2.2 || y > button.y1 + grow + gs * 2.2 {
                continue;
            }
            for px in 0..w {
                let x = px as f32 + 0.5;
                if x < button.x0 - grow - gs * 2.2 || x > button.x1 + grow + gs * 2.2 {
                    continue;
                }
                let d = sd_round_rect(x, y, &glow_area, b_rad + grow);
                let a = smooth(0.5 - d / (gs * 2.2)) * if pressed { 0.28 } else { 0.36 };
                over(&mut buf, (py * w + px) as usize, 59.0, 130.0, 246.0, a);
            }
        }
    } else {
        // Ombre discrète sous le bouton blanc.
        let sh_area = Area {
            y0: button.y0 + 1.5 * s,
            y1: button.y1 + 1.5 * s,
            ..button
        };
        let ss = 2.4 * s;
        let reach_y = 3.0 * s + ss * 2.2;
        for py in 0..h {
            let y = py as f32 + 0.5;
            if (y - (button.y0 + button.h() * 0.5)).abs() > button.h() * 0.5 + reach_y {
                continue;
            }
            for px in 0..w {
                let x = px as f32 + 0.5;
                if x < button.x0 - reach_y || x > button.x1 + reach_y {
                    continue;
                }
                let d = sd_round_rect(x, y, &sh_area, b_rad);
                let a = smooth(0.5 - d / (ss * 2.2)) * 0.35;
                over(&mut buf, (py * w + px) as usize, 0.0, 0.0, 0.0, a);
            }
        }
    }
    for py in 0..h {
        let y = py as f32 + 0.5;
        if y < button.y0 - 1.0 || y > button.y1 + 1.0 {
            continue;
        }
        for px in 0..w {
            let x = px as f32 + 0.5;
            let c = cov(sd_round_rect(x, y, &button, b_rad));
            if c <= 0.0 {
                continue;
            }
            let i = (py * w + px) as usize;
            over(&mut buf, i, fill.0, fill.1, fill.2, c);
            if hover || pressed {
                let d = sd_round_rect(x, y, &button, b_rad);
                let band = (0.5 * s + 0.5 - (d + 0.5 * s).abs()).clamp(0.0, 1.0);
                over(&mut buf, i, 255.0, 255.0, 255.0, band * c * 0.22);
            }
        }
    }
    let (bx0, by0, _, _) = layout.button_box;
    draw_mask(&mut buf, w, h, &texts.button, bx0, by0, ink, 1.0);

    buf
}

pub fn start() {
    std::thread::spawn(|| {
        if let Err(e) = unsafe { run() } {
            crate::log::line(&format!("bandeau du contrôle indisponible : {e}"));
        }
    });
}

struct Ui {
    hwnd: HWND,
    hdc: HDC,
    bits: *mut core::ffi::c_void,
    layout: Layout,
    texts: Texts,
    hand: HCURSOR,
    arrow: HCURSOR,
    hover: bool,
    pressed: bool,
    pos: POINT,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = RefCell::new(None);
}

fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|cell| cell.borrow_mut().as_mut().map(f))
}

/// Envoie les pixels du tampon à la fenêtre calque (alpha prémultiplié).
unsafe fn present(ui: &Ui) {
    if ui.bits.is_null() {
        return;
    }
    let buf = render(&ui.layout, &ui.texts, ui.hover, ui.pressed);
    std::ptr::copy_nonoverlapping(buf.as_ptr(), ui.bits as *mut u32, buf.len());
    let size = SIZE {
        cx: ui.layout.w,
        cy: ui.layout.h,
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    let _ = UpdateLayeredWindow(
        ui.hwnd,
        None,
        Some(&ui.pos),
        Some(&size),
        Some(ui.hdc),
        Some(&POINT::default()),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
}

fn redraw() {
    let _ = with_ui(|ui| unsafe { present(ui) });
}

unsafe extern "system" fn proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let point = || {
        let x = (lparam.0 & 0xffff) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
        (x, y)
    };
    match message {
        WM_MOUSEMOVE => {
            let (x, y) = point();
            let mut changed = false;
            let _ = with_ui(|ui| {
                let over = ui.layout.hit_button(x, y);
                if over != ui.hover {
                    ui.hover = over;
                    changed = true;
                }
                if !over && ui.pressed {
                    ui.pressed = false;
                    changed = true;
                }
                let cursor = if over { ui.hand } else { ui.arrow };
                SetCursor(Some(cursor));
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
            });
            if changed {
                redraw();
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let mut changed = false;
            let _ = with_ui(|ui| {
                if ui.hover || ui.pressed {
                    ui.hover = false;
                    ui.pressed = false;
                    changed = true;
                }
            });
            if changed {
                redraw();
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let over = with_ui(|ui| {
                if ui.hover {
                    SetCursor(Some(ui.hand));
                    true
                } else {
                    SetCursor(Some(ui.arrow));
                    false
                }
            })
            .unwrap_or(false);
            if over {
                return LRESULT(1);
            }
            DefWindowProcW(window, message, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point();
            let mut changed = false;
            let _ = with_ui(|ui| {
                if ui.layout.hit_button(x, y) && !ui.pressed {
                    ui.pressed = true;
                    changed = true;
                    let _ = SetCapture(window);
                }
            });
            if changed {
                redraw();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point();
            let clicked = with_ui(|ui| {
                let was = ui.pressed;
                ui.pressed = false;
                let _ = ReleaseCapture();
                was && ui.layout.hit_button(x, y)
            })
            .unwrap_or(false);
            redraw();
            if clicked {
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

unsafe fn run() -> Result<()> {
    let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let dpi = GetDpiForSystem().max(96);
    let layout = Layout::new(dpi as f32 / 96.0);
    let texts = Texts::build(&layout);

    let instance: HINSTANCE = GetModuleHandleW(None)?.into();
    let arrow = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
    let hand = LoadCursorW(None, IDC_HAND).unwrap_or_default();
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        hCursor: arrow,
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
        layout.w,
        layout.h,
        None,
        None,
        Some(instance),
        None,
    )?;
    // Hors des captures envoyées à l'IA, comme l'anneau de la souris.
    let _ = SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE);

    let dc = CreateCompatibleDC(None);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: layout.w,
            biHeight: -layout.h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    SelectObject(dc, bitmap.into());

    UI.with(|cell| {
        *cell.borrow_mut() = Some(Ui {
            hwnd: window,
            hdc: dc,
            bits,
            layout,
            texts,
            hand,
            arrow,
            hover: false,
            pressed: false,
            pos: POINT::default(),
        });
    });

    let mut shown = false;
    loop {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let wanted = super::status() == "ready" && super::ring::active();
        if wanted != shown {
            if wanted {
                let mut area = RECT::default();
                let _ = SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    Some(&mut area as *mut _ as *mut core::ffi::c_void),
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                );
                let x = area.left + (area.right - area.left - layout.w).max(0) / 2;
                let y = area.top;
                let _ = with_ui(|ui| {
                    ui.hover = false;
                    ui.pressed = false;
                    ui.pos = POINT { x, y };
                    present(ui);
                });
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
                let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(window, SW_HIDE);
            }
            shown = wanted;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

