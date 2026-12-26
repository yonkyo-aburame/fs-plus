//! Curseur de l'IA, posé sur la souris pendant qu'elle travaille, pour la suivre des yeux.
//! La souris saute d'un point à l'autre : le curseur glisse jusqu'à elle.
//! Il laisse passer les clics et n'apparaît pas dans les captures envoyées à l'IA.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::{w, Result};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Côté de l'image, assez grand pour la flèche agrandie par `ZOOM_MAX`.
const SIZE_PX: i32 = 60;
/// Agrandissement maximal sur les écrans à forte mise à l'échelle : la flèche reste discrète.
const ZOOM_MAX: f32 = 1.25;
const FRAME: Duration = Duration::from_millis(16);
/// Affichage après le dernier geste, en millisecondes.
const LINGER: u64 = 20_000;
/// Flèche avant d'arrondir ses angles.
const ARROW: [(f32, f32); 4] = [(0.0, 0.0), (13.0, 5.2), (7.2, 7.2), (5.2, 13.0)];
/// Arrondi des angles et largeur du bord blanc.
const ROUND: f32 = 2.3;
const BORDER: f32 = 1.6;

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

/// Appel en cours. Le curseur reste ensuite un moment : l'IA réfléchit entre deux étapes.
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

/// Le curseur est affiché : l'IA travaille ou vient de finir un geste.
pub fn active() -> bool {
    CALLS.load(SeqCst) > 0 || now() < UNTIL.load(SeqCst)
}

/// La tâche est terminée : plus rien à afficher avant le prochain geste.
pub fn rest() {
    UNTIL.store(0, SeqCst);
}

/// La souris de Windows est remplacée par une image vide.
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Copie de la flèche de Windows, pour les captures de l'IA pendant qu'elle est masquée.
static SAVED: AtomicIsize = AtomicIsize::new(0);

/// Flèche à dessiner dans les captures quand la souris est masquée.
pub fn saved_arrow() -> Option<HICON> {
    let saved = SAVED.load(SeqCst);
    (HIDDEN.load(SeqCst) && saved != 0).then_some(HICON(saved as *mut c_void))
}

/// Masque la souris de Windows : seul le curseur de l'IA reste visible.
unsafe fn hide_mouse() {
    if HIDDEN.load(SeqCst) {
        return;
    }
    if SAVED.load(SeqCst) == 0 {
        if let Ok(copy) = LoadCursorW(None, IDC_ARROW).and_then(|a| CopyIcon(a.into())) {
            SAVED.store(copy.0 as isize, SeqCst);
        }
    }
    let and = [0xFFu8; 128];
    let xor = [0u8; 128];
    for id in [
        OCR_NORMAL,
        OCR_IBEAM,
        OCR_WAIT,
        OCR_CROSS,
        OCR_UP,
        OCR_SIZENWSE,
        OCR_SIZENESW,
        OCR_SIZEWE,
        OCR_SIZENS,
        OCR_SIZEALL,
        OCR_NO,
        OCR_HAND,
        OCR_APPSTARTING,
    ] {
        // Windows détruit le curseur donné : il en faut un nouveau à chaque fois.
        if let Ok(blank) =
            CreateCursor(None, 0, 0, 32, 32, and.as_ptr().cast(), xor.as_ptr().cast())
        {
            let _ = SetSystemCursor(blank, id);
        }
    }
    HIDDEN.store(true, SeqCst);
}

/// Recharge les curseurs choisis dans Windows. Sans effet visible s'ils n'étaient pas masqués.
pub fn restore_mouse() {
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_SETCURSORS,
            0,
            None,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    HIDDEN.store(false, SeqCst);
}

pub fn start() {
    now();
    std::thread::spawn(|| {
        if let Err(e) = unsafe { run() } {
            crate::log::line(&format!("curseur de l'IA indisponible : {e}"));
        }
    });
}

unsafe fn run() -> Result<()> {
    // Positions en vrais pixels, sur ce fil seulement.
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("STATIC"),
        w!("FS Plus"),
        WS_POPUP,
        0,
        0,
        SIZE_PX,
        SIZE_PX,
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
            biWidth: SIZE_PX,
            biHeight: -SIZE_PX,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bitmap = CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    SelectObject(context, bitmap.into());
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (SIZE_PX * SIZE_PX) as usize);
    // Redessiné seulement si la souris passe sur un écran d'une autre échelle.
    let mut drawn = 0.0f32;

    let (mut shown, mut place) = (false, (0.0f32, 0.0f32));
    let (mut held, mut escaped) = (false, 0);
    loop {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
        if !active() || super::allowed().is_err() {
            if shown {
                let _ = ShowWindow(window, SW_HIDE);
                restore_mouse();
                shown = false;
            }
            std::thread::sleep(Duration::from_millis(60));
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
            if HIDDEN.load(SeqCst) {
                restore_mouse();
            }
            std::thread::sleep(FRAME * 10);
            continue;
        }
        let (x, y) = (mouse.x as f32, mouse.y as f32);
        if !shown {
            place = (x, y);
        }
        let zoom = zoom(mouse);
        if zoom != drawn {
            draw(pixels, zoom);
            drawn = zoom;
        }
        let follow = [0.08, 0.16, 0.35][super::speed() as usize];
        place.0 += (x - place.0) * follow;
        place.1 += (y - place.1) * follow;
        update(window, context, place)?;
        // Toujours au-dessus, y compris du bandeau.
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags)?;
        shown = true;
        hide_mouse();
        std::thread::sleep(FRAME);
    }
}

unsafe fn update(window: HWND, context: HDC, place: (f32, f32)) -> Result<()> {
    let half = SIZE_PX / 2;
    let corner = POINT {
        x: place.0.round() as i32 - half,
        y: place.1.round() as i32 - half,
    };
    let size = SIZE {
        cx: SIZE_PX,
        cy: SIZE_PX,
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
        Some(&corner),
        Some(&size),
        Some(context),
        Some(&POINT::default()),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    )
}

/// Échelle de l'écran où se trouve la souris, plafonnée.
unsafe fn zoom(mouse: POINT) -> f32 {
    let (mut x, mut y) = (96u32, 96u32);
    let screen = MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST);
    if GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_err() {
        return 1.0;
    }
    (x as f32 / 96.0).clamp(1.0, ZOOM_MAX)
}

/// Distance au bord de la flèche, négative à l'intérieur.
fn arrow(x: f32, y: f32) -> f32 {
    let (mut nearest, mut inside) = (f32::MAX, false);
    for i in 0..ARROW.len() {
        let (a, b) = (ARROW[i], ARROW[(i + 1) % ARROW.len()]);
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let t = (((x - a.0) * ex + (y - a.1) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        nearest = nearest.min((x - a.0 - ex * t).hypot(y - a.1 - ey * t));
        if (a.1 > y) != (b.1 > y) && x < a.0 + ex * (y - a.1) / ey {
            inside = !inside;
        }
    }
    if inside {
        -nearest
    } else {
        nearest
    }
}

/// Flèche noire aux angles ronds, bordée de blanc. Sa pointe est au milieu de l'image.
fn draw(pixels: &mut [u32], zoom: f32) {
    let middle = SIZE_PX as f32 / 2.0 - 0.5;
    // Le bord arrondi dépasse la flèche : elle est décalée pour que la pointe vise juste.
    let shift = (ROUND + BORDER) * std::f32::consts::FRAC_1_SQRT_2;
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let x = ((i as i32 % SIZE_PX) as f32 - middle) / zoom - shift;
        let y = ((i as i32 / SIZE_PX) as f32 - middle) / zoom - shift;
        let distance = arrow(x, y) - ROUND;
        let alpha = ((BORDER - distance) * zoom + 0.5).clamp(0.0, 1.0);
        let black = (0.5 - distance * zoom).clamp(0.0, 1.0);
        // Gris multiplié par l'opacité, comme Windows le demande.
        let grey = (255.0 * alpha * (1.0 - black) + 17.0 * black) as u32;
        *pixel = ((alpha * 255.0) as u32) << 24 | grey << 16 | grey << 8 | grey;
    }
}
