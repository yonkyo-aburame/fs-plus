//! Anneau lumineux autour de la souris pendant que l'IA travaille, pour la suivre des yeux.
//! La souris saute d'un point à l'autre : l'anneau glisse jusqu'à elle, et pulse au clic.
//! Il laisse passer les clics et n'apparaît pas dans les captures envoyées à l'IA.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::{w, Result};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Côté de la fenêtre à 100 %, avant mise à l'échelle du DPI.
const SIZE_PX: i32 = 160;
const FRAME: Duration = Duration::from_millis(16);
/// Affichage après le dernier geste, en millisecondes.
const LINGER: u64 = 20_000;
/// Rayon de l'anneau à 100 %, en pixels logiques.
const RING: f32 = 22.0;
/// Durée du fondu d'entrée et du fondu de sortie, en secondes.
const FADE_IN: f32 = 0.14;
const FADE_OUT: f32 = 0.26;

static CALLS: AtomicUsize = AtomicUsize::new(0);
/// Fin d'affichage après le dernier appel, en millisecondes depuis le lancement.
static UNTIL: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Échap pressé par l'IA elle-même : à ne pas prendre pour un arrêt.
static OWN_ESCAPE: AtomicU64 = AtomicU64::new(0);

pub fn own_escape() {
    OWN_ESCAPE.store(now() + 500, SeqCst);
}

/// Appel en cours. L'anneau reste ensuite un moment : l'IA réfléchit entre deux étapes.
pub struct Working;

impl Working {
    pub fn new() -> Self {
        CALLS.fetch_add(1, SeqCst);
        Self
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        UNTIL.store(now() + LINGER, SeqCst);
        CALLS.fetch_sub(1, SeqCst);
    }
}

/// L'anneau est affiché : l'IA travaille ou vient de finir un geste.
pub fn active() -> bool {
    CALLS.load(SeqCst) > 0 || now() < UNTIL.load(SeqCst)
}

/// La tâche est terminée : plus rien à afficher avant le prochain geste.
pub fn rest() {
    UNTIL.store(0, SeqCst);
}

pub fn start() {
    now();
    std::thread::spawn(|| {
        if let Err(e) = unsafe { run() } {
            crate::log::line(&format!("anneau de la souris indisponible : {e}"));
        }
    });
}

unsafe fn run() -> Result<()> {
    // Positions en vrais pixels, sur ce fil seulement.
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let scale = (GetDpiForSystem() as f32 / 96.0).clamp(1.0, 4.0);
    let size = (SIZE_PX as f32 * scale).round() as i32;
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("STATIC"),
        w!("FS Plus"),
        WS_POPUP,
        0,
        0,
        size,
        size,
        None,
        None,
        None,
        None,
    )?;
    SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE)?;
    let context = CreateCompatibleDC(None);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bitmap = CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    SelectObject(context, bitmap.into());
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);

    let (mut shown, mut place, mut pulse, mut fade) = (false, (0.0f32, 0.0f32), 1.0f32, 0.0f32);
    let (mut held, mut escaped) = (false, 0);
    let mut last = Instant::now();
    loop {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
        let dt = last.elapsed().as_secs_f32().clamp(0.0, 0.1);
        last = Instant::now();
        let busy = CALLS.load(SeqCst) > 0 || now() <= UNTIL.load(SeqCst);
        if !busy || super::allowed().is_err() {
            if fade > 0.0 {
                // Fondu de sortie : l'anneau s'éteint au lieu de disparaître d'un coup.
                fade = (fade - dt / FADE_OUT).max(0.0);
                if fade > 0.0 {
                    draw(pixels, size, scale, pulse, fade);
                    update(window, context, size, place)?;
                } else {
                    let _ = ShowWindow(window, SW_HIDE);
                    shown = false;
                }
                std::thread::sleep(FRAME);
            } else {
                if shown {
                    let _ = ShowWindow(window, SW_HIDE);
                    shown = false;
                }
                std::thread::sleep(Duration::from_millis(60));
            }
            continue;
        }
        // Arrêt d'urgence : Échap deux fois de suite pendant que l'IA travaille.
        let down = GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0;
        if down && !held && now() > OWN_ESCAPE.load(SeqCst) {
            if escaped > 0 && now() - escaped < 800 {
                super::pause();
            }
            escaped = now();
        }
        held = down;
        let mut mouse = POINT::default();
        // Refusé pendant une demande d'administrateur ou l'écran verrouillé.
        if GetCursorPos(&mut mouse).is_err() {
            std::thread::sleep(FRAME * 10);
            last = Instant::now();
            continue;
        }
        let (x, y) = (mouse.x as f32, mouse.y as f32);
        let clicked = GetAsyncKeyState(VK_LBUTTON.0 as i32) != 0;
        if !shown {
            place = (x, y);
            pulse = 1.0;
        }
        if clicked {
            pulse = 0.0;
        }
        let follow = [0.08, 0.16, 0.35][super::speed() as usize];
        place.0 += (x - place.0) * follow;
        place.1 += (y - place.1) * follow;
        // Le clic se voit quand l'anneau est arrivé.
        if (x - place.0).hypot(y - place.1) < 6.0 {
            pulse = (pulse + 0.03).min(1.0);
        }
        fade = (fade + dt / FADE_IN).min(1.0);
        draw(pixels, size, scale, pulse, fade);
        update(window, context, size, place)?;
        if !shown {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags)?;
            shown = true;
        }
        std::thread::sleep(FRAME);
    }
}

unsafe fn update(window: HWND, context: HDC, size: i32, place: (f32, f32)) -> Result<()> {
    let half = size / 2;
    let corner = POINT {
        x: place.0.round() as i32 - half,
        y: place.1.round() as i32 - half,
    };
    let extent = SIZE { cx: size, cy: size };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    UpdateLayeredWindow(
        window,
        None,
        Some(&corner),
        Some(&extent),
        Some(context),
        Some(&POINT::default()),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    )
}

/// Pinceau d'un contour : couverture lissée sur un pixel autour de `radius`.
fn stroke(distance: f32, radius: f32, width: f32) -> f32 {
    (width - (distance - radius).abs()).clamp(0.0, 1.0)
}

fn smooth(p: f32) -> f32 {
    1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(3)
}

/// Anneau net et lumineux, halo doux, fin disque teinté, et ondes qui s'élargissent au clic.
/// `fade` (0 à 1) module l'opacité de toute la surcouche pour les fondus.
fn draw(pixels: &mut [u32], size: i32, scale: f32, pulse: f32, fade: f32) {
    let fade = fade.clamp(0.0, 1.0);
    let middle = size as f32 / 2.0 - 0.5;
    let r = RING * scale;
    let approach = (1.0 - pulse.clamp(0.0, 1.0)).powi(3);
    // L'anneau se contracte un peu au clic, puis revient à sa place.
    let ring = r * (1.0 - 0.06 * approach);
    let wave1 = r + (8.0 + 22.0 * smooth(pulse)) * scale;
    let wave1_alpha = (1.0 - pulse.clamp(0.0, 1.0)).powf(1.7) * 0.78;
    let p2 = (pulse - 0.16) / 0.84;
    let wave2 = r + (6.0 + 30.0 * smooth(p2)) * scale;
    let wave2_alpha = if pulse > 0.16 {
        (1.0 - p2).powf(2.0) * 0.38
    } else {
        0.0
    };
    let halo_width = 15.0 * scale;
    let width_outer = 2.9 * scale;
    let width_inner = 1.3 * scale;
    let inner_radius = ring - 0.95 * scale;

    for (i, pixel) in pixels.iter_mut().enumerate() {
        let (x, y) = (i as i32 % size, i as i32 / size);
        let distance = (x as f32 - middle).hypot(y as f32 - middle);
        let (mut red, mut green, mut blue, mut alpha) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        // Composition « par-dessus », en couleur prémultipliée.
        let mut over = |cover: f32, color: (f32, f32, f32)| {
            let a = cover.clamp(0.0, 1.0) * fade;
            if a <= 0.0 {
                return;
            }
            let keep = 1.0 - a;
            red = color.0 * a + red * keep;
            green = color.1 * a + green * keep;
            blue = color.2 * a + blue * keep;
            alpha = a + alpha * keep;
        };
        // Fin disque bleu très clair, pour détacher le curseur du fond.
        let disc = (ring - 1.2 * scale - distance).clamp(0.0, 1.0);
        over(disc * 0.065, (191.0, 219.0, 254.0));
        // Halo extérieur doux qui s'éteint progressivement.
        let halo = (1.0 - ((distance - ring).abs() / halo_width).min(1.0)).powf(2.4);
        over(halo * 0.20, (59.0, 130.0, 246.0));
        // Liseré bleu et trait clair intérieur : un rendu net, sans néon.
        over(
            stroke(distance, ring, width_outer) * (0.86 + 0.10 * approach),
            (37.0, 99.0, 235.0),
        );
        over(
            stroke(distance, inner_radius, width_inner) * 0.95,
            (224.0, 242.0, 254.0),
        );
        // Ondes du clic.
        if wave1_alpha > 0.01 {
            over(
                stroke(distance, wave1, 1.9 * scale) * wave1_alpha,
                (96.0, 165.0, 250.0),
            );
        }
        if wave2_alpha > 0.01 {
            over(
                stroke(distance, wave2, 1.4 * scale) * wave2_alpha,
                (147.0, 197.0, 253.0),
            );
        }
        *pixel = ((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24
            | ((red.clamp(0.0, 255.0)) as u32) << 16
            | ((green.clamp(0.0, 255.0)) as u32) << 8
            | blue.clamp(0.0, 255.0) as u32;
    }
}
