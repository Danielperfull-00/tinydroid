//! The device in a window of its own: picture, mouse, wheel, keys, and files that are dropped on it.
//! There is one window, so its state is static; everything runs on the thread of the device.
use super::api::*;
use super::{carry, one};
use tinydroid_core::gfx::geom::IRect;
use tinydroid_core::machine::Machine;
use tinydroid_core::tr;
use tinydroid_core::vm::Sheets;
use std::time::{Duration, Instant};

/// What the window wants from the program
#[derive(Debug, Clone, PartialEq)]
pub enum Ask { Install(String), Say(String), /* an address from the browser */ Link(String), Net, Fps(u32), /* hold it another way */ Turn, /* resize display dynamically */ Resize(i32, i32), /* live DPI */ Dpi(i32), /* text size */ FontScale(f32), /* dark mode */ Night(bool), /* screenshot PNG + clipboard */ Shot, /* count pictures */ Meter, /* fill the monitor */ Full(bool), Game(&'static str), Close }
enum In { Touch(i32, f32, f32), /* where the mouse is, how far to go, whether that is a notch of a wheel */ Wheel(f32, f32, f32, f32, bool), /* down or up, code, shift and the like */ Key(bool, i32, i32), Text(String), /* what an input method is working on */ Half(String) }
struct State {
    wnd: H, tick: H, dev: (i32, i32), dots: i32, bar: i32, client: (i32, i32), at: Rect,
    input: Vec<In>, asks: Vec<Ask>, down: bool, hover: i32, press: i32, high: u16,
    /// the sheet with the picture (carry.rs), if there is one: whether every part of it is right, when it was needed last
    whole: bool, need: Option<Instant>, /* when the last picture came */ came: Option<Instant>, /* when the graphics card has last drawn into the window without us */ alone: Option<Instant>, /* what has come of the picture that is on its way */ parts: carry::Parts, /* a part of the window that has to be drawn again */ again: Rect, 
    /// the moment of the fine clock before which the next picture is not to be seen
    when: i64, /* the computer has not been described yet */ about: bool,
    net: bool, fps: u32, shown: bool, old: H, font: H, leaving: bool, modal: bool, busy: bool,
    turn: Option<*mut dyn FnMut() -> u64>, helper: H, first: Option<Instant>, drawn: bool, next: H,
    /// where the window of a process was that has broken, for the one that comes after it
    place: Rect,
    /// the window fills the monitor; it is to do that once it shows itself; the bar lies over the picture meanwhile; where the window was before
    big: bool, wish: bool, up: bool, back: Rect,
    /// the device was turned to this size, and the window follows with the first picture; pixels of the window for one of the device
    later: Option<(i32, i32)>, zoom: f32, /* is it maximized, and has it got back a size since then that may not fit the way the device is held now */ wide: bool, askew: bool,
    /// keys that are down, whether somebody writes text, whether the character of the last key is not wanted
    /* which keys are down, and what each went down as */ held: Vec<(usize, i32)>, /* an input method works on something; where its list of words belongs, in points of the device */ half: bool, caret: [i32; 4], typing: bool, mute: bool,
    game: bool, how: u8, /* when the mouse has moved last and where, and whether one sees it */ mouse: (i32, i32), moved: Option<Instant>, gone: bool,
    /* freeform dynamic resolution resize; snap once after explicit Ctrl+R rotate; last requested size and drag debounce */ free: bool, snap: bool, last_sz: (i32, i32), drag_sz: (i32, i32), drag_at: Option<Instant>,
    /* Minimalist DeX/MuMu top bar state */ pin: bool, night: bool, pre_full: Option<(i32, i32)>, app_name: String, info_text: String, app_icon: H, app_icon_dc: H, app_icon_old: H, app_icon_has: bool, exe_icon: H, font_bold: H, font_small: H, tray_on: bool, font_scale: f32,
}
static mut S: State = State {
    wnd: 0, tick: 0, dev: (0, 0), dots: 320, bar: 44, client: (0, 0), at: Rect { l: 0, t: 0, r: 0, b: 0 }, input: Vec::new(), asks: Vec::new(), down: false, hover: -1, press: -1, high: 0,
    whole: false, need: None, came: None, alone: None, parts: carry::Parts::NONE, again: Rect { l: 0, t: 0, r: 0, b: 0 }, when: 0, about: true,
    net: true, fps: 0, shown: false, old: 0, font: 0, leaving: false, modal: false, busy: false, turn: None, helper: 0, first: None, drawn: false, next: 0, place: Rect { l: 0, t: 0, r: 0, b: 0 },
    big: false, wish: false, up: false, back: Rect { l: 0, t: 0, r: 0, b: 0 }, later: None, zoom: 1., wide: false, askew: false, held: Vec::new(), half: false, caret: [0; 4], typing: false, mute: false, game: false, how: 0, mouse: (0, 0), moved: None, gone: false,
    free: true, snap: false, last_sz: (0, 0), drag_sz: (0, 0), drag_at: None,
    pin: false, night: false, pre_full: None, app_name: String::new(), info_text: String::new(), app_icon: 0, app_icon_dc: 0, app_icon_old: 0, app_icon_has: false, exe_icon: 0, font_bold: 0, font_small: 0, tray_on: false, font_scale: 1.0,
};
#[allow(static_mut_refs)]
fn s() -> &'static mut State { unsafe { &mut S } }
pub const CLASS: &str = "Tinydroid";
const STYLE: u32 = 0x8207_0000; // borderless resizable window (no WS_CAPTION/WS_SYSMENU -> zero ghost buttons)
const BG_LIGHT: u32 = 0x00f3_f3f3; // #F3F3F3 Windows 11 light titlebar
const FG_LIGHT: u32 = 0x001a_1a1a; // #1A1A1A crisp ink
const HOV_LIGHT: u32 = 0x00e5_e5e5; // #E5E5E5 Windows 11 light hover
const SEP_LIGHT: u32 = 0x00e0_e0e0; // subtle light border
const BG_DARK: u32 = 0x002b_2b2b; // #2B2B2B exact sampled from Phone Link (Plus)
const FG_DARK: u32 = 0x00f0_f0f0; // #F0F0F0 crisp ink
const HOV_DARK: u32 = 0x003d_3d3d; // smooth dark hover
const SEP_DARK: u32 = 0x001f_1f1f; // hairline bottom border
const CLOSE_HOV: u32 = 0x001c_2bc4; // #C42B1C Windows 11 close hover
const BAR_DP: i32 = 32;
/// The successor shows itself: this process is not needed any more.
const GONE: u32 = 0x8001;

/// Before anything asks for sizes: pixels are pixels.
pub fn aware() { unsafe { let f = far("user32.dll", c"SetProcessDpiAwarenessContext"); if f != 0 { let f: unsafe extern "system" fn(isize) -> i32 = std::mem::transmute(f); f(-4); } } }
fn dpi() -> i32 { unsafe { let d = GetDC(0); let v = GetDeviceCaps(d, 88); ReleaseDC(0, d); v.max(96) } }
fn frame(w: i32, h: i32) -> (i32, i32) { (w, h) }
/// The biggest usual screen that fits on this one without scaling: width, height, dots per inch
pub fn fit() -> (i32, i32, i32) {
    let mut a = Rect::default();
    unsafe { SystemParametersInfoW(0x30, 0, &mut a, 0); }
    let bar = 44 * dpi() / 96;
    let l = [(720, 1280, 320), (600, 1066, 266), (540, 960, 240), (480, 854, 213), (432, 768, 192)];
    l.into_iter().find(|s| { let (w, h) = frame(s.0, s.1 + bar); w <= a.r - a.l && h <= a.b - a.t }).unwrap_or((360, 640, 160))
}
/// Does a picture of this size have to grow a lot to fill the monitor?
pub fn grows(w: i32, h: i32) -> bool { unsafe { GetSystemMetrics(0) * 5 >= w * 6 && GetSystemMetrics(1) * 5 >= h * 6 } }
/// The biggest usual screen that this monitor can show pixel by pixel, lying on its side, if that is more than what fits into a window
pub fn most() -> Option<(i32, i32, i32)> {
    let (w, h) = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1)) };
    [(1080, 1920, 480), (900, 1600, 400), (720, 1280, 320)].into_iter().find(|s| s.1 <= w.max(h) && s.0 <= w.min(h)).filter(|s| s.0 > fit().0)
}
/// Usual screens, held upright: pixels, and how many of them there are in an inch
const USUAL: [(i32, i32, i32); 7] = [(432, 768, 192), (480, 854, 213), (540, 960, 240), (600, 1066, 266), (720, 1280, 320), (900, 1600, 400), (1080, 1920, 480)];
/// The smallest of them that hardly has to grow to be n pixels wide
fn enough(n: i32) -> (i32, i32, i32) { USUAL.into_iter().find(|s| s.0 * 20 >= n * 19).unwrap_or(USUAL[USUAL.len() - 1]) }
/// The one below this one, if it still has more pixels than what `fit` says
pub fn less(n: i32) -> Option<(i32, i32, i32)> { USUAL.into_iter().rev().find(|s| s.0 < n).filter(|s| s.0 > fit().0) }
/// The same for the window that this one follows, if it was maximized or somebody has made it bigger: more than what `fit` says. `lies`: the device will lie on its side. A
/// maximized window stays as it is then, any other one turns with it.
pub fn shows(lies: bool) -> Option<(i32, i32, i32)> {
    let o = s().old;
    unsafe {
        // (one without a title fills the monitor, which this one will not do)
        if o == 0 || IsIconic(o) != 0 || GetWindowLongPtrW(o, -16) & 0xc0_0000 == 0 { return None; }
        let mut r = Rect::default();
        GetClientRect(o, &mut r);
        let (w, h) = (r.r, r.b - 44 * dpi() / 96);
        let n = if IsZoomed(o) == 0 { w.min(h) } else if lies { h.min(w * 9 / 16) } else { w.min(h * 9 / 16) };
        Some(enough(n)).filter(|x| x.0 > fit().0)
    }
}
/// Does the window show a picture that has grown so much that one sees it, and would another number of pixels help?
pub fn coarse() -> bool { let t = s(); let (n, d) = ((t.at.r - t.at.l).min(t.at.b - t.at.t), t.dev.0.min(t.dev.1)); t.shown && !t.big && n * 5 >= d * 6 && enough(n).0 > d }
/// Where the data is if nobody can write beside the program
pub fn elsewhere(local: &str) -> String { format!("{local}\\Tinydroid") }
pub fn inherit(old: H) { if unsafe { IsWindow(old) } != 0 { s().old = old; } }
/// Make the window. It shows up with the first picture.
pub fn open(w: i32, h: i32, net: bool) {
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let name = wide(CLASS);
        let icon = LoadIconW(inst, 1);
        let c = WndClass { size: std::mem::size_of::<WndClass>() as u32, style: 0, f: message, cx: 0, wx: 0, inst, icon, cursor: LoadCursorW(0, 32512), back: 0, menu: 0, name: name.as_ptr(), small: icon };
        RegisterClassExW(&c);
        let t = s();
        t.dev = (w, h);
        t.net = net;
        t.bar = BAR_DP * dpi() / 96;
        t.exe_icon = icon;
        if t.app_name.is_empty() { t.app_name = "Tinydroid".into(); }
        t.tick = CreateWaitableTimerExW(0, 0, 2, 0x1f_0003);
        if t.tick == 0 { t.tick = CreateWaitableTimerExW(0, 0, 0, 0x1f_0003); }
        let (fw, fh) = frame(w, h + t.bar);
        let mut a = Rect::default();
        SystemParametersInfoW(0x30, 0, &mut a, 0);
        // a screen that was asked for and is too big starts scaled
        let k = ((a.b - a.t) as f32 / fh as f32).min((a.r - a.l) as f32 / fw as f32).min(1.);
        let (fw, fh) = if k < 1. { frame((w as f32 * k) as i32, ((h + t.bar) as f32 * k) as i32) } else { (fw, fh) };
        t.zoom = k;
        let mut wx = (a.l + a.r - fw) / 2;
        let mut wy = (a.t + a.b - fh) / 2;
        if let Ok(pt) = std::fs::read_to_string(format!("{}\\window.pos", data())) {
            if let Some((px, py)) = pt.trim().split_once(',') {
                if let (Ok(px), Ok(py)) = (px.parse::<i32>(), py.parse::<i32>()) {
                    wx = px.clamp(a.l, (a.r - fw).max(a.l));
                    wy = py.clamp(a.t, (a.b - fh).max(a.t));
                }
            }
        }
        t.wnd = CreateWindowExW(0x10, name.as_ptr(), name.as_ptr(), STYLE, wx, wy, fw, fh, 0, 0, inst, 0);
        ime(false);
        apply_theme();
        if t.pin { SetWindowPos(t.wnd, -1, 0, 0, 0, 0, 0x0013); }
        SetWindowPos(t.wnd, 0, 0, 0, 0, 0, 0x0027); // apply WM_NCCALCSIZE
    }
}
/// Where the bar begins. When the window fills the monitor there is none, unless the mouse asks for it at the lower edge.
fn bar_top() -> i32 { 0 }
fn top_offset() -> i32 { let t = s(); if t.big { 0 } else { t.bar } }
/// The monitor that shows this window: all of it, or without the bar of tasks.
unsafe fn monitor_of(w: H, all: bool) -> Rect { let mut i = [0i32; 10]; i[0] = 40; if GetMonitorInfoW(MonitorFromWindow(w, 2), i.as_mut_ptr()) == 0 { let mut a = Rect::default(); SystemParametersInfoW(0x30, 0, &mut a, 0); return a; } let k = if all { 1 } else { 5 }; Rect { l: i[k], t: i[k + 1], r: i[k + 2], b: i[k + 3] } }
/// Give the window the shape of the device, around the middle of `r` and as far as there is room on the monitor.
unsafe fn shape(r: Rect) {
    let t = s();
    let a = monitor_of(t.wnd, false);
    let (w, h) = (t.dev.0 as f32, t.dev.1 as f32);
    let edge = frame(0, 0);
    let k = t.zoom.min((a.r - a.l - edge.0) as f32 / w).min((a.b - a.t - edge.1 - t.bar) as f32 / h).max(0.1);
    let (fw, fh) = frame((w * k).round() as i32, (h * k).round() as i32 + t.bar);
    let x = ((r.l + r.r - fw) / 2).min(a.r - fw).max(a.l);
    let y = ((r.t + r.b - fh) / 2).min(a.b - fh).max(a.t);
    SetWindowPos(t.wnd, 0, x, y, fw, fh, 0x14);
    layout();
}
/// The device was turned.
pub fn turned(w: i32, h: i32) { s().later = Some((w, h)); }
/// Here is the first picture since then: what there was before has another shape.
unsafe fn follow() {
    let t = s();
    let Some(d) = t.later.take() else { return };
    if d == t.dev { return; }
    t.dev = d;
    carry::free();
    t.whole = false;
    t.again = Rect::default();
    if !t.shown { return; }
    let snap = std::mem::take(&mut t.snap);
    if (!t.free || snap) && !t.big && IsZoomed(t.wnd) == 0 && IsIconic(t.wnd) == 0 { let mut r = Rect::default(); GetWindowRect(t.wnd, &mut r); shape(r); }
    layout();
    InvalidateRect(t.wnd, std::ptr::null(), 0);
}
/// Set dynamic resolution resizing mode (read from storage at startup).
pub fn set_free(on: bool) { s().free = on; }
/// Compute clamped, even Android display dimensions for the current client area.
fn client_dev() -> Option<(i32, i32)> {
    let t = s();
    if t.wnd == 0 || t.big || unsafe { IsIconic(t.wnd) != 0 } { return None; }
    let cw = t.client.0;
    let ch = t.client.1 - t.bar;
    if cw < 100 || ch < 100 { return None; }
    Some((cw.clamp(320, 3840) & !1, ch.clamp(320, 2160) & !1))
}
/// Clamp a requested size to fit comfortably inside the primary monitor work area.
pub fn clamp_size(w: i32, h: i32) -> (i32, i32) {
    let mut a = Rect::default();
    unsafe { SystemParametersInfoW(0x30, 0, &mut a, 0); }
    let edge = frame(0, 0);
    let bar = 44 * dpi() / 96;
    let mw = (a.r - a.l - edge.0).max(320);
    let mh = (a.b - a.t - edge.1 - bar).max(320);
    (w.clamp(320, mw) & !1, h.clamp(320, mh) & !1)
}
/// Queue a dynamic display resize to match the current client area.
fn request_resize(save: bool) {
    let t = s();
    if !t.free || !t.shown { return; }
    let Some((nw, nh)) = client_dev() else { return };
    if (nw, nh) == t.dev && (t.last_sz == (0, 0) || (nw, nh) == t.last_sz) { return; }
    if (nw, nh) != t.last_sz {
        t.last_sz = (nw, nh);
        t.asks.push(Ask::Resize(nw, nh));
    }
    if save { save_geom(); }
}
/// Persist current non-maximized window size and position to storage.
pub fn save_geom() {
    let t = s();
    if t.wnd == 0 || t.big || unsafe { IsZoomed(t.wnd) != 0 || IsIconic(t.wnd) != 0 } { return; }
    if let Some((nw, nh)) = client_dev() {
        let _ = std::fs::write(format!("{}\\window.size", data()), format!("{nw}x{nh}"));
    }
    let mut r = Rect::default();
    unsafe { GetWindowRect(t.wnd, &mut r); }
    let _ = std::fs::write(format!("{}\\window.pos", data()), format!("{},{}", r.l, r.t));
}
/// Toggle dynamic resolution resizing mode and persist it in storage.
fn toggle_free() {
    let t = s();
    t.free = !t.free;
    let _ = std::fs::write(format!("{}\\window.free", data()), if t.free { "1" } else { "0" });
    if t.free {
        t.last_sz = (0, 0);
        request_resize(true);
    } else if !t.big && unsafe { IsZoomed(t.wnd) == 0 && IsIconic(t.wnd) == 0 } {
        unsafe { let mut r = Rect::default(); GetWindowRect(t.wnd, &mut r); shape(r); }
    }
    t.asks.push(Ask::Say(if t.free { "Dynamic resize: ON".into() } else { "Dynamic resize: OFF (fixed aspect)".into() }));
}
/// The whole monitor for the picture, or a window again. The device stays as it is.
unsafe fn fill(on: bool) {
    let t = s();
    if t.big == on { return; }
    if on {
        GetWindowRect(t.wnd, &mut t.back);
        t.pre_full = Some(t.dev);
        (t.big, t.up) = (true, false);
        let m = monitor_of(t.wnd, true);
        SetWindowLongPtrW(t.wnd, -16, 0x8200_0000 | if t.shown { 0x1000_0000 } else { 0 });
        SetWindowPos(t.wnd, if t.pin { -1 } else { 0 }, m.l, m.t, m.r - m.l, m.b - m.t, 0x20);
        if t.free {
            let mw = (m.r - m.l).clamp(320, 3840) & !1;
            let mh = (m.b - m.t).clamp(320, 2160) & !1;
            if (mw, mh) != t.dev {
                t.last_sz = (mw, mh);
                t.asks.push(Ask::Resize(mw, mh));
            }
        }
    } else {
        t.big = false;
        t.up = false;
        SetWindowLongPtrW(t.wnd, -16, STYLE as isize | 0x1000_0000);
        let b = t.back;
        SetWindowPos(t.wnd, if t.pin { -1 } else { -2 }, b.l, b.t, b.r - b.l, b.b - b.t, 0x24);
        apply_theme();
        if !t.free && (b.r - b.l > b.b - b.t) != (t.dev.0 > t.dev.1) { shape(b); }
        if t.free {
            if let Some((pw, ph)) = t.pre_full.take() {
                t.last_sz = (pw, ph);
                t.asks.push(Ask::Resize(pw, ph));
            } else {
                t.last_sz = (0, 0);
                request_resize(false);
            }
        }
    }
    layout();
    InvalidateRect(t.wnd, std::ptr::null(), 0);
}
pub fn set_pin(on: bool) { s().pin = on; }
/// Read Windows 11 system theme (AppsUseLightTheme == 0 -> dark mode).
fn sys_dark() -> bool {
    unsafe {
        let f = far("advapi32.dll", c"RegGetValueW");
        if f == 0 { return true; }
        let f: unsafe extern "system" fn(H, *const u16, *const u16, u32, *mut u32, *mut u32, *mut u32) -> i32 = std::mem::transmute(f);
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let val = wide("AppsUseLightTheme");
        let mut data = 1u32;
        let mut size = 4u32;
        // HKEY_CURRENT_USER = 0x8000_0001u32 as i32 as isize, RRF_RT_REG_DWORD = 0x10
        if f(0x8000_0001u32 as i32 as isize, sub.as_ptr(), val.as_ptr(), 0x10, std::ptr::null_mut(), &mut data, &mut size) == 0 {
            data == 0
        } else {
            true
        }
    }
}
pub fn sys_dark_pub() -> bool { sys_dark() }
fn bar_dark() -> bool { sys_dark() }
unsafe fn apply_theme() {
    let t = s();
    if t.wnd == 0 { return; }
    let f = far("dwmapi.dll", c"DwmSetWindowAttribute");
    if f != 0 {
        let f: unsafe extern "system" fn(H, u32, *const i32, u32) -> i32 = std::mem::transmute(f);
        let dark = if bar_dark() { 1 } else { 0 };
        f(t.wnd, 20, &dark, 4); // immersive dark mode
        f(t.wnd, 33, &2, 4); // DWMWCP_ROUND (Windows 11 rounded corners)
        let border = (if dark != 0 { 0x003a_3a3a } else { SEP_LIGHT }) as i32;
        f(t.wnd, 34, &border, 4); // DWMWA_BORDER_COLOR
    }
    let ext = far("dwmapi.dll", c"DwmExtendFrameIntoClientArea");
    if ext != 0 {
        #[repr(C)] struct Margins { l: i32, r: i32, t: i32, b: i32 }
        let ext: unsafe extern "system" fn(H, *const Margins) -> i32 = std::mem::transmute(ext);
        let m = Margins { l: 0, r: 0, t: 1, b: 0 };
        ext(t.wnd, &m);
    }
}
pub fn set_night(on: bool) { s().night = on; unsafe { apply_theme(); } }
pub fn set_font_scale(f: f32) { s().font_scale = f.clamp(0.6, 2.0); }
fn apply_dpi(dp: i32) {
    let t = s();
    let dp = dp.clamp(120, 640);
    t.dots = dp;
    let _ = std::fs::write(format!("{}\\window.dpi", data()), dp.to_string());
    t.asks.push(Ask::Dpi(dp));
}
fn apply_font_scale(f: f32) {
    let t = s();
    let f = f.clamp(0.6, 2.0);
    t.font_scale = f;
    let _ = std::fs::write(format!("{}\\window.font", data()), format!("{f:.2}"));
    t.asks.push(Ask::FontScale(f));
}
unsafe fn ask_dpi() {
    let t = s();
    let parent = t.wnd;
    let inst = GetModuleHandleW(std::ptr::null());
    let cls = wide("TinydroidDpiDlg");
    static mut DONE: i32 = 0;
    static mut EDIT: H = 0;
    unsafe extern "system" fn dlg_proc(w: H, m: u32, a: usize, b: isize) -> isize {
        match m {
            0x111 => {
                let id = (a & 0xffff) as usize;
                if id == 1 { DONE = 1; return 0; }
                if id == 2 { DONE = -1; return 0; }
            }
            0x10 => { DONE = -1; return 0; }
            0x138 | 0x133 => {
                let dark = bar_dark();
                let bg = if m == 0x133 { if dark { 0x001e_1e1e } else { 0x00ff_ffff } } else { if dark { BG_DARK } else { BG_LIGHT } };
                let f = far("gdi32.dll", c"SetBkColor");
                if f != 0 {
                    let f: unsafe extern "system" fn(H, u32) -> u32 = std::mem::transmute(f);
                    f(a as H, bg);
                }
                SetTextColor(a as H, if dark { FG_DARK } else { FG_LIGHT });
                return CreateSolidBrush(bg);
            }
            _ => {}
        }
        DefWindowProcW(w, m, a, b)
    }
    RegisterClassExW(&WndClass { size: std::mem::size_of::<WndClass>() as u32, style: 0, f: dlg_proc, cx: 0, wx: 0, inst, icon: 0, cursor: LoadCursorW(0, 32512), back: CreateSolidBrush(if bar_dark() { BG_DARK } else { BG_LIGHT }), menu: 0, name: cls.as_ptr(), small: 0 });
    let d = dpi();
    let px = |v: i32| v * d / 96;
    let (dw, dh) = (px(270), px(150));
    let mut pr = Rect::default();
    GetWindowRect(parent, &mut pr);
    let x = (pr.l + pr.r - dw) / 2;
    let y = (pr.t + pr.b - dh) / 2;
    DONE = 0;
    let dlg = CreateWindowExW(0x0000_0001, cls.as_ptr(), wide("DPI manual").as_ptr(), 0x80c8_0000, x, y, dw, dh, parent, 0, inst, 0);
    if dlg == 0 { return; }
    let f = far("dwmapi.dll", c"DwmSetWindowAttribute");
    if f != 0 {
        let f: unsafe extern "system" fn(H, u32, *const i32, u32) -> i32 = std::mem::transmute(f);
        let dark = if bar_dark() { 1 } else { 0 };
        f(dlg, 20, &dark, 4);
        f(dlg, 33, &2, 4);
    }
    let font = CreateFontW(-px(13), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
    let lbl = CreateWindowExW(0, wide("STATIC").as_ptr(), wide("Escribe el DPI (120 – 640):").as_ptr(), 0x5000_0000, px(16), px(16), px(228), px(20), dlg, 0, inst, 0);
    EDIT = CreateWindowExW(0x0000_0200, wide("EDIT").as_ptr(), wide(&t.dots.to_string()).as_ptr(), 0x5001_2080, px(16), px(42), px(228), px(28), dlg, 10, inst, 0);
    let ok_b = CreateWindowExW(0, wide("BUTTON").as_ptr(), wide("Aplicar").as_ptr(), 0x5001_0001, px(84), px(82), px(76), px(28), dlg, 1, inst, 0);
    let cancel_b = CreateWindowExW(0, wide("BUTTON").as_ptr(), wide("Cancelar").as_ptr(), 0x5001_0000, px(168), px(82), px(76), px(28), dlg, 2, inst, 0);
    for c in [lbl, EDIT, ok_b, cancel_b] { SendMessageW(c, 0x30, font as usize, 1); }
    EnableWindow(parent, 0);
    ShowWindow(dlg, 5);
    SetFocus(EDIT);
    SendMessageW(EDIT, 0xB1, 0, -1);
    let mut msg = Msg::default();
    while DONE == 0 {
        let gm = far("user32.dll", c"GetMessageW");
        if gm == 0 { break; }
        let gm: unsafe extern "system" fn(*mut Msg, H, u32, u32) -> i32 = std::mem::transmute(gm);
        if gm(&mut msg, 0, 0, 0) <= 0 { break; }
        if msg.msg == 0x100 {
            if msg.w == 13 { DONE = 1; continue; }
            if msg.w == 27 { DONE = -1; continue; }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    let val = if DONE == 1 {
        let mut buf = [0u16; 32];
        let n = GetWindowTextW(EDIT, buf.as_mut_ptr(), 32) as usize;
        String::from_utf16_lossy(&buf[..n]).trim().parse::<i32>().ok()
    } else { None };
    EnableWindow(parent, 1);
    DestroyWindow(dlg);
    DeleteObject(font);
    SetForegroundWindow(parent);
    if let Some(dp) = val { apply_dpi(dp); }
}
pub fn set_app_info(label: &str, bgra32: Option<&[u8]>) {
    let t = s();
    if !label.is_empty() { t.app_name = label.to_string(); }
    if let Some(px) = bgra32 {
        if px.len() == 32 * 32 * 4 {
            unsafe {
                if t.app_icon_dc != 0 {
                    SelectObject(t.app_icon_dc, t.app_icon_old);
                    DeleteObject(t.app_icon);
                    DeleteDC(t.app_icon_dc);
                    t.app_icon_dc = 0; t.app_icon = 0; t.app_icon_old = 0;
                }
                let i = Bmi { size: 40, w: 32, h: -32, planes: 1, bits: 32, comp: 0, image: 0, xp: 0, yp: 0, used: 0, imp: 0, mask: [0; 3] };
                let mut bits = 0usize;
                let dc = CreateCompatibleDC(0);
                if dc != 0 {
                    let bmp = CreateDIBSection(dc, &i, 0, &mut bits, 0, 0);
                    if bmp != 0 && bits != 0 {
                        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, 32 * 32 * 4);
                        t.app_icon_old = SelectObject(dc, bmp);
                        t.app_icon_dc = dc;
                        t.app_icon = bmp;
                        t.app_icon_has = true;
                    } else { DeleteDC(dc); }
                }
            }
        }
    }
    bar_changed();
}
pub fn set_info(text: &str) { let t = s(); if t.info_text != text { t.info_text = text.to_string(); } }
fn toggle_pin() {
    let t = s();
    t.pin = !t.pin;
    let _ = std::fs::write(format!("{}\\window.pin", data()), if t.pin { "1" } else { "0" });
    unsafe { SetWindowPos(t.wnd, if t.pin { -1 } else { -2 }, 0, 0, 0, 0, 0x0013); }
    bar_changed();
    t.asks.push(Ask::Say(if t.pin { "Siempre encima: ON".into() } else { "Siempre encima: OFF".into() }));
}
fn toggle_night() {
    let t = s();
    t.night = !t.night;
    let _ = std::fs::write(format!("{}\\window.night", data()), if t.night { "1" } else { "0" });
    unsafe { apply_theme(); }
    bar_changed();
    t.asks.push(Ask::Night(t.night));
    t.asks.push(Ask::Say(if t.night { "Modo oscuro: ON".into() } else { "Modo oscuro: OFF".into() }));
}
fn apply_preset(w: i32, h: i32) {
    let t = s();
    let (cw, ch) = if w == 430 && h == 860 {
        // Tall proportional phone ratio (9:19.5) scaled to monitor height
        let mut a = Rect::default();
        unsafe { SystemParametersInfoW(0x30, 0, &mut a, 0); }
        let mh = (a.b - a.t - t.bar - 16).clamp(540, 900) & !1;
        let mw = ((mh as f32 * 9.0 / 19.5).round() as i32).max(320) & !1;
        (mw, mh)
    } else {
        clamp_size(w, h)
    };
    if t.big { unsafe { fill(false); } }
    if unsafe { IsZoomed(t.wnd) != 0 } { unsafe { ShowWindow(t.wnd, 9); } }
    let mut r = Rect::default();
    unsafe { GetWindowRect(t.wnd, &mut r); }
    let (fw, fh) = (cw, ch + t.bar);
    let a = unsafe { monitor_of(t.wnd, false) };
    let x = ((r.l + r.r - fw) / 2).min(a.r - fw).max(a.l);
    let y = ((r.t + r.b - fh) / 2).min(a.b - fh).max(a.t);
    unsafe { SetWindowPos(t.wnd, 0, x, y, fw, fh, 0x14); }
    layout();
    t.last_sz = (cw, ch);
    t.asks.push(Ask::Resize(cw, ch));
    let _ = std::fs::write(format!("{}\\window.size", data()), format!("{cw}x{ch}"));
    save_geom();
}
/// Show a lightweight Windows tray balloon notification.
pub fn notify(title: &str, body: &str) {
    let t = s();
    if t.wnd == 0 { return; }
    let f = far("shell32.dll", c"Shell_NotifyIconW");
    if f == 0 { return; }
    #[repr(C)]
    struct Nid { cb: u32, wnd: H, id: u32, flags: u32, msg: u32, icon: H, tip: [u16; 128], state: u32, mask: u32, info: [u16; 256], ver: u32, info_title: [u16; 64], info_flags: u32, guid: [u8; 16], balloon_icon: H }
    unsafe {
        let f: unsafe extern "system" fn(u32, *mut Nid) -> i32 = std::mem::transmute(f);
        let mut n: Nid = std::mem::zeroed();
        n.cb = std::mem::size_of::<Nid>() as u32;
        n.wnd = t.wnd;
        n.id = 1;
        let put = |dst: &mut [u16], s: &str| { let lim = dst.len() - 1; for (o, c) in dst.iter_mut().zip(s.encode_utf16().take(lim)) { *o = c; } };
        if !t.tray_on {
            n.flags = 0x06; // NIF_ICON | NIF_TIP
            n.icon = t.exe_icon;
            put(&mut n.tip, "Tinydroid");
            if f(0, &mut n) != 0 { t.tray_on = true; } // NIM_ADD
        }
        if t.tray_on {
            n.flags = 0x10; // NIF_INFO
            n.info_flags = 1; // NIIF_INFO
            put(&mut n.info_title, if title.is_empty() { &t.app_name } else { title });
            put(&mut n.info, body);
            f(1, &mut n); // NIM_MODIFY
        }
    }
}
pub fn copy_dib(w: i32, h: i32, argb: &[u32]) {
    if w <= 0 || h <= 0 || argb.len() < (w * h) as usize { return; }
    let hdr = 40usize;
    let body = (w * h * 4) as usize;
    unsafe {
        if !(0..15).any(|i| { if i > 0 { Sleep(5); } OpenClipboard(s().wnd) != 0 }) { return; }
        EmptyClipboard();
        let mem = GlobalAlloc(0x0002, hdr + body);
        if mem != 0 {
            let p = GlobalLock(mem) as *mut u8;
            if !p.is_null() {
                let bmi = Bmi { size: 40, w, h: -h, planes: 1, bits: 32, comp: 0, image: body as u32, xp: 0, yp: 0, used: 0, imp: 0, mask: [0; 3] };
                std::ptr::copy_nonoverlapping(&bmi as *const Bmi as *const u8, p, hdr);
                let out = std::slice::from_raw_parts_mut(p.add(hdr) as *mut u32, (w * h) as usize);
                // Screen grab pixels are RGBA (0xAABBGGRR LE); Windows CF_DIB wants BGRA (0xAARRGGBB LE).
                for (d, &c) in out.iter_mut().zip(argb.iter()) {
                    let r = c & 0xff; let g = (c >> 8) & 0xff; let b = (c >> 16) & 0xff;
                    *d = 0xff00_0000 | (r << 16) | (g << 8) | b;
                }
                GlobalUnlock(mem);
                if SetClipboardData(8, mem) == 0 { GlobalFree(mem); }
            } else { GlobalFree(mem); }
        }
        CloseClipboard();
    }
}
/// As it was left the last time this app ran
pub fn full(on: bool) { let t = s(); if t.shown { unsafe { fill(on); } } else { t.wish = on; } }
pub fn typing(on: bool) { let t = s(); t.typing = on; if on { release(); } unsafe { settle(false); ime(on) } }
// ---- input methods: Windows shows their lists of words, what they work on stands in the app ----
macro_rules! imm { ($n:expr, $($t:ty),*) => {{ let f = far("imm32.dll", $n); if f == 0 { None } else { Some(std::mem::transmute::<usize, unsafe extern "system" fn($($t),*) -> isize>(f)) } }} }
/// Without a field for text the keys belong to the app: an input method would keep them.
unsafe fn ime(on: bool) {
    let w = s().wnd;
    if w == 0 { return; }
    if let Some(f) = imm!(c"ImmAssociateContextEx", H, H, u32) { f(w, 0, if on { 0x10 } else { 0 }); }
}
/// Something with the context of the window
unsafe fn with(f: impl FnOnce(H)) {
    let w = s().wnd;
    let (Some(get), Some(back)) = (imm!(c"ImmGetContext", H), imm!(c"ImmReleaseContext", H, H)) else { return };
    let c = get(w) as H;
    if c != 0 { f(c); back(w, c); }
}
/// It is to end what it works on: that stays as it is, or goes.
unsafe fn settle(keep: bool) { if !s().half { return; } with(|c| if let Some(f) = imm!(c"ImmNotifyIME", H, u32, u32, u32) { f(c, 0x15, if keep { 1 } else { 4 }, 0); }); }
/// 8: what it works on, 0x800: what has come out of it
unsafe fn worded(what: u32) -> String {
    let mut v = vec![];
    with(|c| if let Some(f) = imm!(c"ImmGetCompositionStringW", H, u32, *mut u16, u32) {
        let n = f(c, what, std::ptr::null_mut(), 0) as i32;
        if n > 0 { v.resize(n as usize / 2, 0u16); f(c, what, v.as_mut_ptr(), n as u32); }
    });
    String::from_utf16_lossy(&v)
}
/// Where the caret is, in points of the device: the list of words opens below it.
pub fn caret(l: i32, t: i32, r: i32, b: i32) { s().caret = [l, t, r, b]; unsafe { beside() } }
unsafe fn beside() {
    let t = s();
    let x = |v: i32| t.at.l + (v as i64 * (t.at.r - t.at.l) as i64 / t.dev.0.max(1) as i64) as i32;
    let y = |v: i32| t.at.t + (v as i64 * (t.at.b - t.at.t) as i64 / t.dev.1.max(1) as i64) as i32;
    let [l, u, r, b] = t.caret;
    // a view that is not a field for text (a web page) does not say where in it one writes: that is where somebody has tapped
    let q = if (b - u) * 160 > 96 * t.dots { Rect { l: t.mouse.0, t: t.mouse.1 - 12, r: t.mouse.0 + 1, b: t.mouse.1 + 12 } } else { Rect { l: x(l), t: y(u), r: x(r).max(x(l) + 1), b: y(b).max(y(u) + 1) } };
    with(|c| {
        // CANDIDATEFORM: the list, CFS_EXCLUDE (it leaves this rectangle free), a point, the rectangle; COMPOSITIONFORM: CFS_FORCE_POSITION and the same
        if let Some(f) = imm!(c"ImmSetCandidateWindow", H, *const [i32; 8]) { f(c, &[0, 0x80, q.l, q.b, q.l, q.t, q.r, q.b]); }
        if let Some(f) = imm!(c"ImmSetCompositionWindow", H, *const [i32; 7]) { f(c, &[0x20, q.l, q.t, q.l, q.t, q.r, q.b]); }
    });
}
/// Mode for games: is it on, and what was chosen
pub fn game(on: bool) { s().game = on; }
pub fn playing() -> bool { s().game }
fn layout() {
    let t = s();
    let mut r = Rect::default();
    unsafe { GetClientRect(t.wnd, &mut r); }
    t.client = (r.r, r.b);
    let top = top_offset();
    let mut at = inside((t.client.0, (t.client.1 - top).max(1)), t.dev);
    at.t += top;
    at.b += top;
    t.at = at;
}
/// Where a device of this size is seen in so much room
fn inside((cw, ch): (i32, i32), (w, h): (i32, i32)) -> Rect {
    let ch = ch.max(1);
    // a few pixels more than needed are no reason to scale
    let k = (cw as f32 / w as f32).min(ch as f32 / h as f32);
    let (aw, ah) = if k >= 1. && k < 1.02 { (w, h) } else { ((w as f32 * k).round() as i32, (h as f32 * k).round() as i32) };
    let (l, y) = ((cw - aw) / 2, (ch - ah) / 2);
    Rect { l, t: y, r: l + aw, b: y + ah }
}
/// The same for the window of another process, which does not fill the monitor (check.rs presses there)
pub fn seen(w: H, dev: (i32, i32)) -> Rect { let mut r = Rect::default(); unsafe { GetClientRect(w, &mut r); } let top = BAR_DP * dpi() / 96; let mut a = inside((r.r, r.b - top), dev); a.t += top; a.b += top; a }
/// Does the picture fit as it is? Otherwise it is scaled, and that needs all of it.
fn fits() -> bool { let t = s(); (t.at.r - t.at.l, t.at.b - t.at.t) == t.dev }
/// The way from the sheet into the window, for this part of the picture or all of it
fn job(parts: Option<carry::Parts>) -> carry::Job {
    let t = s();
    // the bar may lie over it. A game may have as much memory as it wants, and is seen all at once
    let cut = if t.big && t.up { Rect { l: 0, t: 0, r: t.client.0, b: t.bar } } else { Rect::default() };
    carry::Job { wnd: t.wnd, parts: parts.unwrap_or(carry::Parts::of(IRect::new(0, 0, t.dev.0, t.dev.1))), at: t.at, cut, whole: t.game }
}
/// How the last `n` pictures came into the window, for the log; 0: from now on
pub fn way(n: u32) -> String {
    let (c, ms, work, most, early) = carry::cost();
    if n == 0 || c == 0 { return String::new(); }
    let a = s().at;
    format!(" in a window of {}x{}, copied {c}x in {ms:.1} ms (processor {work:.1}, {most:.0} at most), waited {early:.1} ms for its time{}", a.r - a.l, a.b - a.t, monitor().map_or(String::new(), |m| format!(", monitor {:.0} Hz", 1e9 / m.1 as f64)))
}
/// Where the picture is, for whoever draws it alone. A game that turns the device goes on like that, and its picture is the first one of the new shape: nothing comes through
/// `kept` or `show` then
pub fn place() -> Option<(H, Rect)> { let t = s(); if t.later.is_some() { unsafe { follow(); } } if t.shown && !t.leaving && t.at.r > t.at.l && t.at.b > t.at.t { Some((t.wnd, t.at)) } else { None } }
/// The graphics card has drawn a picture there by itself: something moves, only that no sheet is needed for it
pub fn drew() { s().alone = Some(Instant::now()); super::quick(true); }
/// The window itself, 0 without one
pub fn handle() -> H { s().wnd }
/// Width and height of the device, and dots per inch
pub fn device() -> (i32, i32, i32) { let t = s(); (t.dev.0, t.dev.1, t.dots) }
pub fn dots(n: i32) { s().dots = n; }
/// Can the window take a picture? One that nobody sees need not be drawn.
pub fn ready() -> bool { let t = s(); !t.leaving && (!t.shown || unsafe { IsIconic(t.wnd) } == 0) }
/// Memory for the next picture. The window keeps what is in it. So a sheet is needed only as long as something moves, or if the window has another size than the device,
/// or until it is there. Without one parts come through `show`.
pub fn kept(w: i32, h: i32, moving: bool) -> Option<Sheets> {
    super::gl::hide();
    let t = s();
    if t.later.is_some() { unsafe { follow(); } }
    if (w, h) != t.dev { return None; }
    // small things that change all the time move, too, and have their time (`hold`)
    let moving = t.came.replace(Instant::now()).is_some_and(|c| c.elapsed() < Duration::from_millis(100)) || moving;
    if !carry::there() { t.whole = false; if !moving && t.shown && fits() { return None; } }
    if moving || !carry::there() { t.need = Some(Instant::now()); }
    if moving { super::quick(true); }
    let (to, last) = carry::begin(t.dev)?;
    Some(Sheets { to: to as *mut u8, last: if t.whole && last != 0 { Some(last as *const u8) } else { None }, stride: w as usize * 4, turned: true })
}
/// All of it is there, and this has changed.
pub fn there(changed: &[IRect]) {
    let t = s();
    t.whole = true;
    let mut p = carry::Parts::NONE;
    for r in changed { p.add(*r); }
    if t.shown { carry::go(job(Some(p)), t.when); }
}
/// New lines of the picture, where there is no sheet. (With 16 bits for each pixel there may be one: it gets them, and what has changed is copied from there when
/// all of it is done.)
pub fn show(all: &IRect, part: &IRect, px: &[u8], stride: usize, more: bool) {
    super::gl::hide();
    let t = s();
    if t.later.is_some() { unsafe { follow(); } }
    let (w, h) = t.dev;
    let last = part.b == all.b && !more;
    if !carry::there() {
        if stride >= part.w() as usize * 4 && t.shown && fits() { carry::small(&job(None), t.dev, part, px, stride); return; }
        t.whole = false;
        // the rest of it, too
        if !t.shown || !fits() { t.again = Rect { l: 0, t: 0, r: w, b: h }; }
    }
    if !carry::lines((w, h), part, px, stride) || part.b < all.b { return; }
    t.parts.add(*all);
    if !last { return; }
    let parts = std::mem::replace(&mut t.parts, carry::Parts::NONE);
    t.need = Some(Instant::now());
    super::quick(true);
    if parts.all().contains(&IRect::new(0, 0, w, h)) { t.whole = true; }
    if t.shown && (t.whole || fits()) { carry::go(job(Some(parts)), t.when); }
}
/// The rates to choose from (tinydroid.Prefs has the same ones)
const RATES: [u32; 5] = [0, 30, 60, 90, 120];
const DPIS: [i32; 8] = [120, 160, 200, 240, 280, 320, 400, 480];
const FONT_SCALES: [(f32, &str); 7] = [
    (0.75, "75% (Muy pequeño)"),
    (0.85, "85% (Pequeño)"),
    (1.00, "100% (Normal)"),
    (1.15, "115% (Grande)"),
    (1.30, "130% (Más grande)"),
    (1.50, "150% (Muy grande)"),
    (1.75, "175% (Enorme)"),
];
const PRESETS: [(i32, i32, &str); 6] = [
    (430, 860, "Teléfono  430×860"),
    (540, 960, "Teléfono grande  540×960"),
    (1024, 768, "Tablet  1024×768"),
    (1280, 720, "Escritorio  1280×720"),
    (1600, 900, "Panorámico  1600×900"),
    (1920, 1080, "Full HD  1920×1080"),
];
pub fn middle(_i: i32) -> i32 { 50 }
fn btn_rect(i: i32) -> Rect {
    let t = s();
    let d = dpi();
    let cw = 42 * d / 96;
    let w = t.client.0;
    let h = t.bar;
    match i {
        0 => Rect { l: 0, t: 0, r: 38 * d / 96, b: h },            // Back arrow (far left)
        1 => Rect { l: w - cw * 5, t: 0, r: w - cw * 4, b: h },    // Switch apps
        2 => Rect { l: w - cw * 4, t: 0, r: w - cw * 3, b: h },    // More menu (...)
        3 => Rect { l: w - cw * 3, t: 0, r: w - cw * 2, b: h },    // Minimize
        4 => Rect { l: w - cw * 2, t: 0, r: w - cw, b: h },        // Maximize/Restore
        5 => Rect { l: w - cw, t: 0, r: w, b: h },                 // Close
        _ => Rect::default(),
    }
}
fn button(x: i32, y: i32) -> i32 {
    let t = s();
    if t.big && !t.up { return -1; }
    if y < 0 || y >= t.bar || x < 0 || x >= t.client.0 { return -1; }
    for i in 0..=5 {
        let r = btn_rect(i);
        if x >= r.l && x < r.r && y >= r.t && y < r.b { return i; }
    }
    -1
}
unsafe fn draw_bar(dc: H) {
    let t = s();
    let d = dpi();
    let px = |v: i32| v * d / 96;
    let dark = bar_dark();
    let (bg_c, fg_c, hov_c, sep_c) = if dark { (BG_DARK, FG_DARK, HOV_DARK, SEP_DARK) } else { (BG_LIGHT, FG_LIGHT, HOV_LIGHT, SEP_LIGHT) };

    let bg = CreateSolidBrush(bg_c);
    FillRect(dc, &Rect { l: 0, t: 0, r: t.client.0, b: t.bar }, bg);
    DeleteObject(bg);

    // Hairline bottom separator (no vertical divider — matches Plus/Phone Link)
    let sep = CreateSolidBrush(sep_c);
    FillRect(dc, &Rect { l: 0, t: t.bar - 1, r: t.client.0, b: t.bar }, sep);
    DeleteObject(sep);

    // Native Windows 11 fonts: Segoe UI 12px regular + Segoe Fluent Icons
    if t.font_bold == 0 { t.font_bold = CreateFontW(-px(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()); }
    if t.font_small == 0 {
        let mut f = CreateFontW(-px(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe Fluent Icons").as_ptr());
        if f == 0 { f = CreateFontW(-px(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe MDL2 Assets").as_ptr()); }
        t.font_small = f;
    }
    if t.font == 0 {
        let mut f = CreateFontW(-px(10), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe Fluent Icons").as_ptr());
        if f == 0 { f = CreateFontW(-px(10), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe MDL2 Assets").as_ptr()); }
        t.font = f;
    }

    let hov = CreateSolidBrush(hov_c);
    let red = CreateSolidBrush(CLOSE_HOV);
    SetBkMode(dc, 1);

    let old_f = SelectObject(dc, t.font_small);
    let zoomed = IsZoomed(t.wnd) != 0;
    let glyphs = [
        "\u{E72B}",                                    // ← Back
        "\u{E7C4}",                                    // Overlapping windows (Switch apps)
        "\u{E712}",                                    // More (...) exact Plus/Phone Link menu
        "\u{E921}",                                    // ─ Minimize
        if zoomed { "\u{E923}" } else { "\u{E922}" }, // ❐ / □ Maximize
        "\u{E8BB}",                                    // × Close
    ];
    for (i, g) in glyphs.iter().enumerate() {
        let mut r = btn_rect(i as i32);
        if r.r <= r.l { continue; }
        SelectObject(dc, if i < 3 { t.font_small } else { t.font });
        let is_close_hov = i == 5 && t.hover == 5;
        if t.hover == i as i32 {
            FillRect(dc, &Rect { l: r.l, t: r.t, r: r.r, b: r.b - 1 }, if is_close_hov { red } else { hov });
        }
        SetTextColor(dc, if is_close_hov { 0x00ff_ffff } else if i >= 3 && dark && t.hover != i as i32 { 0x00c8_c8c8 } else { fg_c });
        DrawTextW(dc, wide(g).as_ptr(), -1, &mut r, 0x0025 | 0x0100); // DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOCLIP
    }
    DeleteObject(hov);
    DeleteObject(red);

    // App icon (18x18) right after Back arrow, centered vertically
    let ix = btn_rect(0).r + px(4);
    let isz = px(18);
    let iy = (t.bar - isz) / 2;
    if t.app_icon_has && t.app_icon_dc != 0 {
        let ab = far("msimg32.dll", c"AlphaBlend");
        if ab != 0 {
            let ab: unsafe extern "system" fn(H, i32, i32, i32, i32, H, i32, i32, i32, i32, u32) -> i32 = std::mem::transmute(ab);
            ab(dc, ix, iy, isz, isz, t.app_icon_dc, 0, 0, 32, 32, 0x01ff_0000);
        } else {
            BitBlt(dc, ix, iy, isz.min(32), isz.min(32), t.app_icon_dc, 0, 0, 0x00cc_0020);
        }
    } else if t.exe_icon != 0 {
        let di = far("user32.dll", c"DrawIconEx");
        if di != 0 {
            let di: unsafe extern "system" fn(H, i32, i32, H, i32, i32, u32, H, u32) -> i32 = std::mem::transmute(di);
            di(dc, ix, iy, t.exe_icon, isz, isz, 0, 0, 3);
        }
    }

    let tx = ix + isz + px(9);
    let max_r = btn_rect(1).l - px(8);
    if max_r > tx {
        SelectObject(dc, t.font_bold);
        SetTextColor(dc, fg_c);
        let mut nr = Rect { l: tx, t: 0, r: max_r, b: t.bar };
        DrawTextW(dc, wide(&t.app_name).as_ptr(), -1, &mut nr, 0x0024 | 0x8000); // DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS
    }
    SelectObject(dc, old_f);
}
/// List installed user apps from storage/data/system/apps/*.txt: (label, guest_apk_path).
fn installed_apps() -> Vec<(String, String)> {
    let dir = format!("{}\\data\\system\\apps", data());
    let Ok(rd) = std::fs::read_dir(&dir) else { return vec![]; };
    let mut apps = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("data-app-") || !name.ends_with(".txt") { continue; }
        let Ok(txt) = std::fs::read_to_string(entry.path()) else { continue; };
        let lines: Vec<&str> = txt.lines().collect();
        if lines.len() < 3 { continue; }
        let label = lines[2].trim();
        let pkg = lines[1].trim();
        let base = name.trim_start_matches("data-app-").trim_end_matches(".txt");
        let path = format!("/data/app/{base}");
        let disp = if label.is_empty() { pkg.to_string() } else { label.to_string() };
        apps.push((disp, path));
    }
    apps.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    apps
}
/// Open the quick app switcher popup beneath the ⊞ button.
unsafe fn switch_app() {
    let t = s();
    let m = CreatePopupMenu();
    if m == 0 { return; }
    let apps = installed_apps();
    let add = |f: u32, id: usize, x: &str| { AppendMenuW(m, f, id, wide(x).as_ptr()); };
    add(if t.app_name == "Tinydroid" { 8 } else { 0 }, 1, "Inicio");
    if !apps.is_empty() {
        add(0x800, 0, "");
        for (i, (label, _)) in apps.iter().enumerate().take(40) {
            let cur = label.eq_ignore_ascii_case(&t.app_name);
            add(if cur { 8 } else { 0 }, 100 + i, label);
        }
    }
    add(0x800, 0, "");
    add(0, 2, "Abrir APK...");
    let r = btn_rect(1);
    let mut p = Point { x: r.r, y: t.bar };
    ClientToScreen(t.wnd, &mut p);
    let i = TrackPopupMenu(m, 0x10a, p.x, p.y, 0, t.wnd, 0);
    DestroyMenu(m);
    if i == 1 {
        t.asks.push(Ask::Install(String::new()));
    } else if i == 2 {
        pick(None);
    } else if i >= 100 {
        if let Some((_, path)) = apps.get((i - 100) as usize) {
            t.asks.push(Ask::Install(path.clone()));
        }
    }
}
/// Open the clean Spanish dropdown menu anchored below the right-side menu (≡) button.
unsafe fn choose() {
    let t = s();
    let m = CreatePopupMenu();
    if m == 0 { return; }
    let sub_sz = CreatePopupMenu();
    let sub_dpi = CreatePopupMenu();
    let sub_txt = CreatePopupMenu();
    let sub_fps = CreatePopupMenu();
    let sub_game = CreatePopupMenu();
    let add = |menu: H, f: u32, id: usize, x: &str| { AppendMenuW(menu, f, id, wide(x).as_ptr()); };

    add(m, 0, 1, "Inicio");
    add(m, 0, 2, "Abrir APK...");
    add(m, if t.net { 8 } else { 0 }, 3, if t.net { "Red: Activada" } else { "Red: Desactivada" });
    add(m, 0x800, 0, "");
    add(m, if t.dev.0 <= 500 && t.dev.1 >= 700 { 8 } else { 0 }, 40, "Modo Teléfono (430×860)");
    add(m, if t.dev == (1024, 768) { 8 } else { 0 }, 42, "Modo Tablet (1024×768)");
    add(m, if t.dev == (1280, 720) { 8 } else { 0 }, 43, "Modo Escritorio (1280×720)");
    add(m, 0x800, 0, "");
    add(m, if t.free { 8 } else { 0 }, 13, "Tamaño dinámico\tCtrl+Shift+D");
    for (i, (_, _, label)) in PRESETS.iter().enumerate() { add(sub_sz, 0, 40 + i, label); }
    add(m, 0x10, sub_sz as usize, "Otros tamaños");
    for (i, &dp) in DPIS.iter().enumerate() {
        let lbl = match dp {
            120 => "120 DPI (Ultra compacto)",
            160 => "160 DPI (Muy compacto)",
            200 => "200 DPI (Compacto)",
            240 => "240 DPI (Normal)",
            280 => "280 DPI (Mediano)",
            320 => "320 DPI (Grande)",
            400 => "400 DPI (Más grande)",
            _ => "480 DPI (Extra grande)",
        };
        add(sub_dpi, if t.dots == dp { 8 } else { 0 }, 50 + i, lbl);
    }
    add(sub_dpi, 0x800, 0, "");
    add(sub_dpi, 0, 58, "Más pequeño  (-10 DPI)");
    add(sub_dpi, 0, 59, "Más grande  (+10 DPI)");
    add(sub_dpi, 0, 70, "DPI manual...");
    add(m, 0x10, sub_dpi as usize, &format!("Visualización / DPI: {}", t.dots));
    for (i, &(fs, lbl)) in FONT_SCALES.iter().enumerate() {
        add(sub_txt, if (t.font_scale - fs).abs() < 0.02 { 8 } else { 0 }, 80 + i, lbl);
    }
    add(m, 0x10, sub_txt as usize, &format!("Tamaño de texto: {}%", (t.font_scale * 100.0).round() as i32));
    add(m, if t.night { 8 } else { 0 }, 14, "Modo oscuro");
    add(m, 0, 10, "Rotar pantalla\tCtrl+R");
    add(m, 0x800, 0, "");
    for (i, &r) in RATES.iter().enumerate() {
        let lbl = if r == 0 { "Dinámico (sigue al monitor)".to_string() } else { format!("{r} FPS") };
        add(sub_fps, if r == t.fps { 8 } else { 0 }, 60 + i, &lbl);
    }
    add(m, 0x10, sub_fps as usize, &if t.fps == 0 { "FPS: Dinámico".to_string() } else { format!("FPS: {}", t.fps) });
    for (i, x) in ["Automático", "Activado", "Desactivado"].iter().enumerate() { add(sub_game, if t.how == i as u8 { 8 } else { 0 }, 20 + i, x); }
    add(m, 0x10, sub_game as usize, match t.how { 1 => "Modo juego: Activado", 2 => "Modo juego: Desactivado", _ => "Modo juego: Auto" });
    add(m, if t.pin { 8 } else { 0 }, 15, "Siempre encima");
    add(m, 0, 16, "Captura de pantalla\tCtrl+Shift+S");
    add(m, 0, 11, "Mostrar FPS\tF10");
    add(m, if t.big { 8 } else { 0 }, 12, if t.big { "Salir de pantalla completa\tF11" } else { "Pantalla completa\tF11" });
    add(m, 0x800, 0, "");
    let info_lbl = if t.info_text.is_empty() { format!("{}×{}", t.dev.0, t.dev.1) } else { format!("{}×{}  ·  {}", t.dev.0, t.dev.1, t.info_text) };
    add(m, 0x01 | 0x02, 0, &info_lbl);

    let r = btn_rect(2);
    let mut p = Point { x: r.r, y: t.bar };
    ClientToScreen(t.wnd, &mut p);
    // TPM_RIGHTALIGN (0x8) | TPM_TOPALIGN (0x0) | TPM_RETURNCMD (0x100) | TPM_RIGHTBUTTON (0x2)
    let i = TrackPopupMenu(m, 0x10a, p.x, p.y, 0, t.wnd, 0);
    DestroyMenu(m);
    match i {
        1 => key(3),
        2 => pick(None),
        3 => t.asks.push(Ask::Net),
        10 => { t.snap = true; t.asks.push(Ask::Turn); }
        11 => t.asks.push(Ask::Meter),
        12 => toggle(),
        13 => toggle_free(),
        14 => toggle_night(),
        15 => toggle_pin(),
        16 => t.asks.push(Ask::Shot),
        20..=22 => t.asks.push(Ask::Game(["auto", "on", "off"][i as usize - 20])),
        40..=45 => { let (pw, ph, _) = PRESETS[i as usize - 40]; apply_preset(pw, ph); }
        50..=57 => apply_dpi(DPIS[i as usize - 50]),
        58 => apply_dpi(t.dots - 10),
        59 => apply_dpi(t.dots + 10),
        70 => ask_dpi(),
        80..=86 => apply_font_scale(FONT_SCALES[i as usize - 80].0),
        60..=64 => t.asks.push(Ask::Fps(RATES[i as usize - 60])),
        _ => {}
    }
}
/// Which of the three was chosen for games: 0 as the app is, 1 always, 2 never
pub fn chosen(n: u8) { s().how = n; }
unsafe fn toggle() { let on = !s().big; fill(on); s().asks.push(Ask::Full(on)); }
/// What the device runs with now
pub fn fps(n: u32) { let t = s(); if t.fps != n { t.fps = n; if t.shown { bar_changed(); } } }
/// Something has happened on another thread.
pub fn wake() { unsafe { PostMessageW(s().wnd, 0, 0, 0); } }
/// The beat of the monitor: how long ago it began with a picture, and the time from one to the next, in ns. Windows puts
/// together what the monitor shows once for each, so whoever begins with a picture just after that has all of the time.
pub fn monitor() -> Option<(u64, u64)> {
    static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let f = *F.get_or_init(|| unsafe { far("dwmapi.dll", c"DwmGetCompositionTimingInfo") });
    if f == 0 { return None; }
    let f: unsafe extern "system" fn(H, *mut u32) -> i32 = unsafe { std::mem::transmute(f) };
    // DWM_TIMING_INFO, 292 bytes without gaps: the period at 12, the last beat at 28, in units of the fine clock
    let mut b = [0u32; 73];
    b[0] = 292;
    let (mut now, mut hz) = (0i64, 0i64);
    unsafe {
        if f(0, b.as_mut_ptr()) != 0 || QueryPerformanceFrequency(&mut hz) == 0 || QueryPerformanceCounter(&mut now) == 0 || hz <= 0 { return None; }
        let at = |o: usize| (b.as_ptr() as *const u8).add(o).cast::<i64>().read_unaligned();
        let (every, last) = (at(12), at(28));
        let ns = |v: i64| (v as i128 * 1_000_000_000 / hz as i128) as i64;
        let (e, d) = (ns(every), ns(now - last));
        // 20 to 1000 pictures a second, and a beat that is not long ago
        if !(1_000_000..=50_000_000).contains(&e) || d < -e * 3 || d > 1_000_000_000 { return None; }
        Some((d.rem_euclid(e) as u64, e as u64))
    }
}
/// A grid for about `hz` pictures a second that agrees with the monitor, if there is one: every beat of it, or every second, third..; and the monitor's own
pub fn beat(now: u64, hz: u32, game: bool) -> Option<(u64, u64, u64)> {
    let (ago, e) = monitor()?;
    let n = tinydroid_core::fw::pulse::fit(e, hz, game)?;
    Some((now.saturating_sub(ago) + 300_000, e * n as u64, e))
}
/// The next picture has to wait so long (ns) until somebody may see it.
pub fn hold(ns: u64) { s().when = if ns == 0 { 0 } else { carry::after(ns) }; }
/// The buttons at the bottom say something else now.
pub fn bar_changed() { let t = s(); let r = Rect { l: 0, t: 0, r: t.client.0, b: t.bar }; unsafe { InvalidateRect(t.wnd, &r, 0); } }
fn point(x: i32, y: i32) -> (f32, f32) { let t = s(); let a = t.at; ((x - a.l) as f32 * t.dev.0 as f32 / (a.r - a.l).max(1) as f32, (y - a.t) as f32 * t.dev.1 as f32 / (a.b - a.t).max(1) as f32) }
/// Shift, Ctrl and the left Alt as Android counts them
fn meta() -> i32 { let d = |k| unsafe { GetKeyState(k) < 0 }; (if d(0x10) { 0x41 } else { 0 }) | (if d(0x11) { 0x3000 } else { 0 }) | if unsafe { GetKeyState(0x14) } & 1 != 0 { 0x10_0000 } else { 0 } }
fn key(c: i32) { let m = meta(); let i = &mut s().input; i.push(In::Key(true, c, m)); i.push(In::Key(false, c, m)); }
/// Nothing is held down any more: somebody else gets the keys.
fn release() { let t = s(); for (_, c) in std::mem::take(&mut t.held) { t.input.push(In::Key(false, c, 0)); } }
/// Which key of the keyboard this is. What it stands for may be something else when it comes up: with Shift on the number pad, or when somebody writes text by then. (Programs that press keys do not always say which one)
fn which(a: usize, b: isize) -> usize { let k = b as usize >> 16 & 0x1ff; if k & 0xff != 0 { k } else { 0x200 | a } }
/// The number that a key has in Android. Those with characters on them are keys only when nobody writes text.
fn code(a: usize, b: isize, typing: bool) -> i32 {
    let far = b >> 24 & 1 != 0;
    let k = match a { 8 => 67, 9 => 61, 13 => 66, 27 => 4, 33 => 92, 34 => 93, 35 => 123, 36 => 122, 37 => 21, 38 => 19, 39 => 22, 40 => 20, 46 => 112, 93 => 82, _ => 0 };
    if k != 0 || typing { return k; }
    match a {
        0x20 => 62, 0x30..=0x39 => a as i32 - 0x30 + 7, 0x41..=0x5a => a as i32 - 0x41 + 29, 0x60..=0x69 => a as i32 - 0x60 + 144,
        0x10 => if b >> 16 & 0xff == 0x36 { 60 } else { 59 }, 0x11 => if far { 114 } else { 113 }, 0x70..=0x78 => a as i32 - 0x70 + 131, 0x7b => 142,
        0xbc => 55, 0xbe => 56, 0xbd => 69, 0xbb => 70, 0xba => 74, 0xde => 75, 0xdb => 71, 0xdd => 72, 0xdc => 73, 0xbf => 76, 0xc0 => 68, 0x6a => 155, 0x6b => 157, 0x6d => 156, 0x6e => 158, 0x6f => 154, _ => 0,
    }
}
fn paste() {
    unsafe {
        // only one can have it open at a time, and many look at what was just copied
        if !(0..20).any(|i| { if i > 0 { Sleep(5); } OpenClipboard(s().wnd) != 0 }) { return; }
        let h = GetClipboardData(13);
        if h != 0 { let p = GlobalLock(h); if !p.is_null() { let n = (0..100_000).take_while(|i| *p.add(*i) != 0).count(); let v = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); GlobalUnlock(h); s().input.push(In::Text(v)); } }
        CloseClipboard();
    }
}
unsafe extern "system" fn message(w: H, m: u32, a: usize, b: isize) -> isize {
    let t = s();
    let at = (b as i16 as i32, (b >> 16) as i16 as i32);
    if t.leaving {
        // the memory of this process is gone already; only what is static may be used
        match m { one::WELL => return one::version() as isize, /* the next one may have another shape: what lies behind this one is seen again */ GONE => { ShowWindow(w, 0); TerminateProcess(GetCurrentProcess(), 0); } 0x0f => { let mut p: Paint = std::mem::zeroed(); BeginPaint(w, &mut p); EndPaint(w, &p); return 0; } 0x14 => return 1, /* closed before the next app is there: it goes, too */ 0x10 => { TerminateProcess(t.next, 0); TerminateProcess(GetCurrentProcess(), 0); } _ => {} }
        return DefWindowProcW(w, m, a, b);
    }
    match m {
        one::WELL => return one::version() as isize,
        // from another process of this program
        0x4a => {
            let c = &*(b as *const one::Copied);
            if c.n > 1 << 20 || c.p.is_null() { return 0; }
            let s = String::from_utf8_lossy(std::slice::from_raw_parts(c.p, c.n as usize)).into_owned();
            match (c.kind, s.split_once('\n')) {
                (one::LINK, Some((d, u))) if d.eq_ignore_ascii_case(&data()) => t.asks.push(Ask::Link(u.into())),
                // (one helper at a time)
                (one::FILES, _) if t.helper == 0 => take(&s.lines().map(String::from).collect::<Vec<_>>()),
                _ => return 0,
            }
            return 1;
        }
        0x83 => {
            if a != 0 && !t.big && IsZoomed(w) != 0 {
                let m = monitor_of(w, false);
                let r = &mut *(b as *mut Rect);
                *r = m;
            }
            return 0;
        }
        0x85 => return 0,
        0x86 => return 1,
        0x1a => { apply_theme(); bar_changed(); }
        0x84 => {
            let mut p = Point { x: at.0, y: at.1 };
            ScreenToClient(w, &mut p);
            if !t.big && IsZoomed(w) == 0 {
                let g = (6 * dpi() / 96).max(5);
                let (cw, ch) = t.client;
                let left = p.x < g;
                let right = p.x >= cw - g;
                let top = p.y < g;
                let bot = p.y >= ch - g;
                if top && left { return 13; }
                if top && right { return 14; }
                if bot && left { return 16; }
                if bot && right { return 17; }
                if left { return 10; }
                if right { return 11; }
                if top { return 12; }
                if bot { return 15; }
            }
            if (!t.big || t.up) && p.y >= 0 && p.y < t.bar {
                if button(p.x, p.y) >= 0 { return 1; }
                return 2; // HTCAPTION (drag, double-click maximize, system menu)
            }
            return 1;
        }
        0x0f => {
            let mut p: Paint = std::mem::zeroed();
            let dc = BeginPaint(w, &mut p);
            let (c, v) = (t.client, t.at);
            let top = top_offset();
            let bg = CreateSolidBrush(if t.big { 0 } else if bar_dark() { BG_DARK } else { BG_LIGHT });
            if !t.big || t.up { draw_bar(dc); }
            for r in [Rect { l: 0, t: top, r: c.0, b: v.t }, Rect { l: 0, t: v.b, r: c.0, b: c.1 }, Rect { l: 0, t: v.t.max(top), r: v.l, b: v.b }, Rect { l: v.r, t: v.t.max(top), r: c.0, b: v.b }] { if r.r > r.l && r.b > r.t { FillRect(dc, &r, bg); } }
            DeleteObject(bg);
            let q = Rect { l: p.rc.l.max(v.l) - v.l, t: p.rc.t.max(v.t) - v.t, r: p.rc.r.min(v.r) - v.l, b: p.rc.b.min(v.b) - v.t };
            if t.whole { carry::paint(dc, &job(None)); } else if q.r > q.l && q.b > q.t { t.again = if !fits() { Rect { l: 0, t: 0, r: t.dev.0, b: t.dev.1 } } else if t.again.r == 0 { q } else { let o = t.again; Rect { l: o.l.min(q.l), t: o.t.min(q.t), r: o.r.max(q.r), b: o.b.max(q.b) } }; }
            EndPaint(w, &p);
            return 0;
        }
        0x14 => return 1,
        0x05 => {
            // the size it had before it was maximized may be that of a device that stood
            if a == 0 && t.wide && !t.big && !t.free { t.askew = true; }
            let was_wide = t.wide;
            if a != 1 { t.wide = a == 2; }
            if a != 1 && t.wnd != 0 {
                if t.font != 0 { DeleteObject(t.font); t.font = 0; }
                layout();
                if t.free && t.shown && !t.big {
                    if t.modal {
                        if let Some(sz) = client_dev() {
                            if sz != t.drag_sz { t.drag_sz = sz; t.drag_at = Some(Instant::now()); }
                        }
                    } else if a == 2 || was_wide {
                        request_resize(false);
                    }
                }
                InvalidateRect(w, std::ptr::null(), 0);
            }
            return 0;
        }
        0x201 | 0x203 => {
            // who taps somewhere else is done with the word
            settle(true);
            let i = button(at.0, at.1);
            SetCapture(w);
            if i >= 0 { t.press = i; return 0; }
            t.down = true;
            let p = point(at.0, at.1);
            t.input.push(In::Touch(0, p.0, p.1));
            return 0;
        }
        0x200 => {
            if at != t.mouse || t.moved.is_none() { t.mouse = at; t.moved = Some(Instant::now()); if t.gone { t.gone = false; SetCursor(LoadCursorW(0, 32512)); } }
            if t.big && !t.down {
                let up = at.1 <= if t.up { t.bar + 14 } else { 4 };
                if up != t.up { t.up = true; bar_changed(); t.up = up; }
            }
            if t.down {
                let p = point(at.0, at.1);
                // one is enough for a turn of the device
                if let Some(In::Touch(2, x, y)) = t.input.last_mut() { (*x, *y) = p; } else { t.input.push(In::Touch(2, p.0, p.1)); }
            } else {
                let i = button(at.0, at.1);
                if i != t.hover { if t.hover < 0 { TrackMouseEvent(&mut Track { size: 24, flags: 2, wnd: w, time: 0 }); } t.hover = i; bar_changed(); }
            }
            return 0;
        }
        0x202 => {
            let i = button(at.0, at.1);
            let (d, p) = (std::mem::take(&mut t.down), std::mem::replace(&mut t.press, -1));
            ReleaseCapture();
            if d { let p = point(at.0, at.1); t.input.push(In::Touch(1, p.0, p.1)); }
            if p >= 0 && p == i { match i { 0 => key(4), 1 => switch_app(), 2 => choose(), 3 => { ShowWindow(w, 6); }, 4 => { ShowWindow(w, if IsZoomed(w) != 0 { 9 } else { 3 }); }, 5 => { PostMessageW(w, 0x10, 0, 0); }, _ => {} } }
            return 0;
        }
        0x215 => { if t.down { t.down = false; t.input.push(In::Touch(3, 0., 0.)); } return 0; }
        0x2a3 => { if t.hover >= 0 { t.hover = -1; bar_changed(); } if t.up { bar_changed(); t.up = false; } return 0; }
        // a mouse that rests is in the way of a film or a game
        0x20 => { if t.gone && b as u16 == 1 { SetCursor(0); return 1; } }
        0x08 => { release(); if t.hover >= 0 { t.hover = -1; bar_changed(); } return 0; }
        0x205 | 0x20c => { key(4); return if m == 0x20c { 1 } else { 0 }; }
        // the wheel is a finger that drags (Wm.wheel); a touchpad sends the same in small steps, and to the side as well
        0x20a | 0x20e => {
            let mut p = Point { x: at.0, y: at.1 };
            ScreenToClient(w, &mut p);
            let ((x, y), n) = (point(p.x, p.y), (a >> 16) as i16);
            if t.down || x < 0. || y < 0. || x >= t.dev.0 as f32 || y >= t.dev.1 as f32 { return 0; }
            let far = n as f32 / 120. * t.dev.0.min(t.dev.1) as f32 * 0.2;
            let (dx, dy) = if m == 0x20a { (0., far) } else { (-far, 0.) };
            if let Some(In::Wheel(_, _, u, v, _)) = t.input.last_mut() { *u += dx; *v += dy; } else { t.input.push(In::Wheel(x, y, dx, dy, n % 120 == 0)); }
            return 0;
        }
        0x100 | 0x104 => {
            // AltGr is Ctrl and Alt for Windows, and types something on many keyboards
            let (ctrl, alt, again) = (GetKeyState(0x11) < 0, GetKeyState(0x12) < 0, b >> 30 & 1 != 0);
            if a == 0x56 && ctrl && !alt { paste(); return 0; }
            // what is for the window and not for the device
            if a == 0x52 && ctrl && !alt { if !again { t.snap = true; t.asks.push(Ask::Turn); } t.mute = true; return 0; }
            if a == 0x44 && ctrl && !alt && GetKeyState(0x10) < 0 { if !again { toggle_free(); } t.mute = true; return 0; }
            if a == 0x53 && ctrl && !alt && GetKeyState(0x10) < 0 { if !again { t.asks.push(Ask::Shot); } t.mute = true; return 0; }
            if a == 0x09 && ctrl && !alt { if !again { switch_app(); } t.mute = true; return 0; }
            if a == 0x7a || a == 13 && alt { if !again { toggle(); } return 0; }
            if a == 0x79 { if !again { t.asks.push(Ask::Meter); } return 0; }
            // (Ctrl+Shift+F9 is for the keys of a game and never a text: core/src/keymap.rs)
            let k = which(a, b);
            let (c, down) = match t.held.iter().find(|h| h.0 == k) { Some(h) => (h.1, true), None => (code(a, b, t.typing && !(a == 0x78 && ctrl && GetKeyState(0x10) < 0)), false) };
            t.mute = c != 0 && !alt;
            if t.mute { let m = meta(); t.input.push(In::Key(true, c, m)); if !down { t.held.push((k, c)); } return 0; }
        }
        0x101 | 0x105 => {
            // (with both Shift keys down Windows says nothing of the one that comes up first, but it knows: VK_LSHIFT and VK_RSHIFT)
            let (k, m, n, input) = (which(a, b), meta(), t.held.len(), &mut t.input);
            t.held.retain(|h| { let up = h.0 == k || a == 0x10 && matches!(h.1, 59 | 60) && GetKeyState(h.1 - 59 + 0xa0) >= 0; if up { input.push(In::Key(false, h.1, m)); } !up });
            if t.held.len() < n { return 0; }
        }
        0x102 => {
            // it has come as a key already
            if t.mute { return 0; }
            let c = a as u16;
            if (0xd800..0xdc00).contains(&c) { t.high = c; return 0; }
            let u = if (0xdc00..0xe000).contains(&c) { vec![t.high, c] } else { vec![c] };
            if c >= 32 && c != 127 { let x = String::from_utf16_lossy(&u); if let Some(In::Text(y)) = t.input.last_mut() { y.push_str(&x); } else { t.input.push(In::Text(x)); } }
            return 0;
        }
        // from programs that write for somebody: a whole character. The first question is whether that is understood.
        0x109 => { if a == 0xffff { return 1; } if let Some(c) = char::from_u32(a as u32).filter(|c| !c.is_control()) { t.input.push(In::Text(c.into())); } return 0; }
        // an input method (WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_COMPOSITION): what it works on is shown by the app, the rest by Windows
        0x281 => return DefWindowProcW(w, m, a, b & !0x8000_0000),
        0x10d => { beside(); t.input.push(In::Half(String::new())); return 0; }
        0x10e => { if std::mem::take(&mut t.half) { t.input.push(In::Half(String::new())); } return 0; }
        0x10f => {
            if b & 0x800 != 0 { let x = worded(0x800); t.half = false; if !x.is_empty() { t.input.push(In::Text(x)); } }
            if b & 8 != 0 || b == 0 { let x = if b == 0 { String::new() } else { worded(8) }; if t.half || !x.is_empty() { t.half = !x.is_empty(); t.input.push(In::Half(x)); } }
            return 0;
        }
        0x10 => { save_geom(); t.asks.push(Ask::Close); return 0; }
        0x16 => { if a != 0 { t.asks.push(Ask::Close); let e = Instant::now() + Duration::from_secs(3); while Instant::now() < e { step(); } } return 0; }
        0x233 => {
            let (q, f) = (far("shell32.dll", c"DragQueryFileW"), far("shell32.dll", c"DragFinish"));
            if q != 0 && f != 0 {
                let q: unsafe extern "system" fn(usize, u32, *mut u16, u32) -> u32 = std::mem::transmute(q);
                let f: unsafe extern "system" fn(usize) = std::mem::transmute(f);
                let mut b = vec![0u16; 32768];
                let l: Vec<String> = (0..q(a, u32::MAX, std::ptr::null_mut(), 0).min(100)).map(|i| { let n = q(a, i, b.as_mut_ptr(), 32768) as usize; String::from_utf16_lossy(&b[..n]) }).collect();
                f(a);
                take(&l);
            }
            return 0;
        }
        // while a window is moved, Windows runs a loop of its own: the device goes on with a timer
        // (and a menu keeps it for itself when a key comes up)
        0x231 | 0x211 => { if m == 0x211 { release(); } t.modal = true; SetTimer(w, 1, 10, 0); }
        0x232 | 0x212 => {
            t.modal = false;
            t.drag_at = None;
            KillTimer(w, 1);
            // from now on somebody wants it in this size, whichever way the device is held
            if m == 0x232 && !t.big && IsZoomed(w) == 0 {
                t.zoom = (t.at.r - t.at.l) as f32 / t.dev.0 as f32;
                if t.free { request_resize(true); }
            }
        }
        0x113 => {
            if t.modal {
                if t.free && t.drag_at.is_some_and(|at| at.elapsed() >= Duration::from_millis(120)) {
                    t.drag_at = None;
                    request_resize(false);
                }
                step();
            }
            return 0;
        }
        0x2e0 => { let r = &*(b as *const Rect); t.bar = BAR_DP * (a & 0xffff) as i32 / 96; for f in [&mut t.font, &mut t.font_bold, &mut t.font_small] { if *f != 0 { DeleteObject(*f); *f = 0; } } SetWindowPos(w, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x14); return 0; }
        _ => {}
    }
    DefWindowProcW(w, m, a, b)
}
/// One turn of the device. Returns how long it can sleep.
unsafe fn step() -> u64 {
    let t = s();
    if t.busy { return 5_000_000; }
    t.busy = true;
    super::BEAT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = match t.turn { Some(f) => (*f)(), None => 5_000_000 };
    t.busy = false;
    d
}
/// The loop of the program: messages, a turn of the device, sleep.
pub fn run(turn: &mut dyn FnMut() -> u64) -> ! {
    unsafe {
        s().turn = Some(std::mem::transmute::<&mut dyn FnMut() -> u64, *mut dyn FnMut() -> u64>(turn));
        loop {
            messages();
            let mut d = step();
            let t = s();
            if !t.input.is_empty() || !t.asks.is_empty() { continue; }
            if t.helper != 0 { d = d.min(100_000_000); }
            if d > 200_000 {
                // the timer, and the bell of the sockets
                let (mut h, mut n) = ([0 as H; 3], 0);
                if t.tick != 0 { let due = -((d.min(3_600_000_000_000) / 100) as i64); if SetWaitableTimer(t.tick, &due, 0, 0, 0, 0) != 0 { h[0] = t.tick; n = 1; } }
                let ms = if n == 1 { u32::MAX } else { (d / 1_000_000).clamp(1, 60_000) as u32 };
                let bell = super::sock::bell();
                if bell != 0 { h[n] = bell; n += 1; }
                let at = n.wrapping_sub(1);
                // and that of the other hands
                let more = super::sock::hands();
                if more != 0 { h[n] = more; n += 1; }
                tinydroid_core::hands::sleep(|| if super::resting(|| MsgWaitForMultipleObjectsEx(n as u32, h.as_ptr(), ms, 0x4ff, 4)) as usize == at && bell != 0 { super::sock::heard(); });
            }
        }
    }
}
unsafe fn messages() { let mut m = Msg::default(); while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 { TranslateMessage(&m); DispatchMessageW(&m); } }
/// Input in, pixels out.
pub fn pump(m: &mut Machine) {
    let t = s();
    // (while somebody drags it Windows has its own idea of how big it is)
    if t.askew && !t.modal {
        t.askew = false;
        unsafe { if !t.free && !t.big && IsZoomed(t.wnd) == 0 && IsIconic(t.wnd) == 0 && (t.client.0 > t.client.1 - t.bar) != (t.dev.0 > t.dev.1) { let mut r = Rect::default(); GetWindowRect(t.wnd, &mut r); shape(r); } }
    }
    for i in std::mem::take(&mut t.input) { match i { In::Touch(a, x, y) => m.touch(a, x, y), In::Wheel(x, y, dx, dy, n) => m.wheel(x, y, dx, dy, n), In::Key(d, c, k) => m.key(!d as i32, c, k), In::Text(x) => m.text(&x), In::Half(x) => m.compose(&x) } }
    let r = std::mem::take(&mut t.again);
    if r.r > r.l { m.expose(IRect::new(r.l, r.t, r.r, r.b)); }
    if !t.shown {
        // an app starts with an empty window: wait for what it draws itself, but not for ever. It may say that it has drawn a moment after the picture has come, and
        // then no other one need follow for a long time
        let f = *t.first.get_or_insert_with(Instant::now);
        if t.whole && (t.drawn || f.elapsed() > Duration::from_millis(if t.old == 0 { 300 } else { 4000 })) { reveal(); }
        return;
    }
    if t.big && !t.gone && !t.up && t.moved.is_some_and(|m| m.elapsed() > Duration::from_secs(3)) { t.gone = true; unsafe { SetCursor(0); } }
    // nothing moves any more
    let still = |t: Option<Instant>| t.map_or(true, |n| n.elapsed() > Duration::from_millis(1500));
    if still(t.need) { if still(t.alone) { super::quick(false); } if carry::bytes() != 0 && fits() { carry::free(); t.whole = false; } }
    // once, when the app has begun with whatever it does
    if t.about && unsafe { GetTickCount64().wrapping_sub(SINCE) > 3000 } {
        t.about = false;
        eprintln!("computer: {}; screen {}x{} dpi {}, in a window of {}x{}, FPS {}{}", super::computer(), t.dev.0, t.dev.1, t.dots, t.at.r - t.at.l, t.at.b - t.at.t, t.fps, if t.game { ", game mode" } else { "" });
    }
}
/// The clock that all processes have
pub fn ms() -> u64 { unsafe { GetTickCount64() } }
/// The first picture is there: take the place of the window before.
fn reveal() {
    let t = s();
    t.shown = true;
    unsafe { SINCE = GetTickCount64(); }
    // from the moment on in which the last process let go of everything
    let took = std::env::var("TINYDROID_LEFT").ok().and_then(|v| { let mut w = v.split(' ').map(|x| x.parse::<u64>().ok()); Some((w.next()??, w.next()??)) });
    std::env::remove_var("TINYDROID_LEFT");
    eprintln!("the window is there{}", took.map_or(String::new(), |(a, b)| format!(", {} ms after the one before ended ({} of them with its files)", unsafe { SINCE.saturating_sub(a) }, b.saturating_sub(a))));
    layout();
    unsafe {
        let o = std::mem::take(&mut t.old);
        let mut r = Rect::default();
        if o == 0 || IsWindow(o) == 0 {
            let p = t.place;
            if !t.free && p.r - p.l > 100 && p.b - p.t > 100 {
                let k = ((p.r - p.l) as f32 / t.dev.0 as f32).min((p.b - p.t - t.bar) as f32 / t.dev.1 as f32);
                if k > 0.1 && (k < 0.98 || k > 1.02) { t.zoom = k; }
                shape(p);
            } else if !t.free && t.dev.0 > t.dev.1 { GetWindowRect(t.wnd, &mut r); shape(r); }
            if t.wish { fill(true); }
            ShowWindow(t.wnd, 10);
            SetForegroundWindow(t.wnd);
            return;
        }
        GetWindowRect(o, &mut r);
        // one without a title fills the monitor
        let was = GetWindowLongPtrW(o, -16) & 0xc0_0000 == 0;
        if IsIconic(o) != 0 { shape(r); ShowWindow(t.wnd, 7); }
        else if IsZoomed(o) != 0 && !t.wish { ShowWindow(t.wnd, 3); }
        else {
            let (edge, lies) = (frame(0, 0), t.dev.0 > t.dev.1);
            let (ow, oh) = ((r.r - r.l - edge.0) as f32, (r.b - r.t - edge.1 - t.bar) as f32);
            if !was && IsZoomed(o) == 0 {
                // as big as it was, whichever way the device was held
                let (w, h) = if (ow > oh) == lies { t.dev } else { (t.dev.1, t.dev.0) };
                let k = (ow / w as f32).min(oh / h as f32);
                if k > 0.1 && (k < 0.98 || k > 1.02) { t.zoom = k; } else { t.zoom = 1.; }
            }
            if !was && (t.free || (ow > oh) == lies) { SetWindowPos(t.wnd, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x14); } else { shape(r); }
            if t.wish { fill(true); }
            SetWindowPos(t.wnd, 0, 0, 0, 0, 0, 0x43);
        }
        layout();
        if t.free && !t.big && IsIconic(t.wnd) == 0 { request_resize(true); }
        SetForegroundWindow(t.wnd);
        messages();
        PostMessageW(o, GONE, 0, 0);
    }
}
pub fn asks() -> Vec<Ask> {
    let t = s();
    if t.helper != 0 && unsafe { WaitForSingleObject(t.helper, 0) } == 0 {
        let mut c = 1;
        unsafe { GetExitCodeProcess(t.helper, &mut c); CloseHandle(t.helper); }
        t.helper = 0;
        if c == 0 { if let Ok(p) = crate::disk::text(picked(&data())) { t.asks.push(match p.strip_prefix("say ") { Some(x) => Ask::Say(x.into()), None => Ask::Install(p) }); } }
    }
    std::mem::take(&mut t.asks)
}
/// The app has drawn itself.
pub fn drawn() { s().drawn = true; }
pub fn title(x: &str) { unsafe { SetWindowTextW(s().wnd, wide(x).as_ptr()); } }
pub fn yes(q: &str) -> bool { super::resting(|| unsafe { MessageBoxW(s().wnd, wide(q).as_ptr(), wide("Tinydroid").as_ptr(), 0x24) == 6 }) }
/// `q`: paragraphs. Without the heap, because it may be the heap that is broken
pub unsafe fn ask(q: &[&str], how: u32) -> i32 {
    static mut B: [u16; 1024] = [0; 1024];
    let mut n = 0;
    for p in q.iter().filter(|p| !p.is_empty()) { for c in (if n > 0 { "\n\n" } else { "" }).encode_utf16().chain(p.encode_utf16()) { if n < 1023 { B[n] = c; n += 1; } } }
    B[n] = 0;
    #[allow(static_mut_refs)]
    super::resting(|| MessageBoxW(if s().shown && how & 0x4_0000 == 0 { s().wnd } else { 0 }, B.as_ptr(), [84u16, 105, 110, 121, 100, 114, 111, 105, 100, 0].as_ptr(), how | 0x1_0000))
}
pub fn say(q: &[&str]) { unsafe { ask(q, 0x30); } }
/// The last message. Its window belongs to nobody, because the one of the device does not answer any more.
pub fn farewell() { unsafe { ask(&[tr!("Tinydroid stopped because of an error."), crate::details()], 0x5_0030); } }
/// The end. Libraries are not asked: some of them wait for threads that are gone already.
pub fn quit() -> ! { super::sound::stop(); end(0) }
/// The same for a run without a window. At the end of a process Windows stops its threads first, and whoever waits for one of them afterwards fails.
pub fn end(code: u32) -> ! { use std::io::Write; let _ = std::io::stdout().flush(); unsafe { TerminateProcess(GetCurrentProcess(), code); } std::process::exit(code as i32) }
pub fn shown() -> bool { s().shown }
/// Has the next process been asked to take the window?
pub fn leaving() -> bool { s().leaving }
/// Is there no process before this one that would go on if this one ends?
pub fn alone_here() -> bool { !s().leaving && (s().shown || s().old == 0) }
/// The device does not get on. Should it end? (Asked by another thread, and in front of everything: a question that belongs to a window waits until that one answers.)
pub fn stuck() -> bool {
    let q = if s().shown { [tr!("This app isn't responding."), "", tr!("Open it again? If not, Tinydroid keeps waiting.")] }
        else if alone_here() { [tr!("Tinydroid got stuck while starting."), crate::details(), tr!("Close Tinydroid?")] }
        else { [tr!("This app got stuck while opening."), crate::details(), tr!("Go back to the home screen?")] };
    unsafe { ask(&q, 0x4_0034) == 6 }
}

// ---- a process that breaks is followed by a new one ----
/// A command line that is ready before anything goes wrong, and where the numbers belong in it: whoever is in trouble needs neither memory nor locks for it.
struct Ready { line: [u16; 4096], at: usize }
/// For the app that runs here, and for the home screen
static mut RISE: [Ready; 2] = [const { Ready { line: [0; 4096], at: 0 } }; 2];
/// When the window appeared, in ms of the system
static mut SINCE: u64 = 0;
/// Error, process, the window: left, top, right, bottom, and where in the program it was; each as eight digits
const NUMBERS: usize = 7;
#[allow(static_mut_refs)]
pub fn remember(app: Option<&[String]>, home: &[String]) {
    let Ok(p) = std::env::current_exe() else { return };
    for (k, a) in [app, Some(home)].into_iter().enumerate() {
        let Some(a) = a else { continue };
        let mut l = vec![];
        quote(&mut l, &p.to_string_lossy());
        for x in a { quote(&mut l, x); }
        for x in ["--rose", &"0".repeat(NUMBERS * 8)] { quote(&mut l, x); }
        unsafe { let r = &mut RISE[k]; if l.len() < r.line.len() { r.line[..l.len()].copy_from_slice(&l); r.line[l.len()] = 0; r.at = l.len() - NUMBERS * 8; } }
    }
}
/// This process cannot go on: the app comes back in a new one, at the same place. An app that has not even run for half a minute gives way to the
/// home screen, or it would come back for ever. False: there is nobody who could follow.
#[allow(static_mut_refs)]
pub unsafe fn rise(code: u32) -> bool {
    let t = s();
    if !t.shown { return false; }
    let long = GetTickCount64().wrapping_sub(SINCE) > 30_000;
    let r = &mut RISE[if long && RISE[0].at != 0 { 0 } else { 1 }];
    // the home screen itself does not get on
    if r.at == 0 || !long && RISE[0].at == 0 { return false; }
    let mut w = Rect::default();
    if t.big { w = t.back; } else if IsIconic(t.wnd) == 0 { GetWindowRect(t.wnd, &mut w); }
    for (i, v) in [code, GetCurrentProcessId(), w.l as u32, w.t as u32, w.r as u32, w.b as u32, super::BROKE.load(std::sync::atomic::Ordering::Relaxed)].iter().enumerate() { for k in 0..8 { r.line[r.at + i * 8 + k] = b"0123456789abcdef"[(v >> (28 - 4 * k) & 15) as usize] as u16; } }
    let i = Startup { size: 104, text: [0; 3], nums: [0; 8], show: 0, res: 0, more: 0, std: [0; 3] };
    let mut o = Started { process: 0, thread: 0, pid: 0, tid: 0 };
    if CreateProcessW(std::ptr::null(), r.line.as_mut_ptr(), 0, 0, 0, 0, 0, std::ptr::null(), &i, &mut o) == 0 { return false; }
    one::give(o.process);
    AllowSetForegroundWindow(o.pid);
    true
}
/// For tests: as if this app had run for long
pub fn long_enough() { unsafe { SINCE = 0; } }
/// The other side: wait until the broken one is gone, and take its place. Returns what it died of, and where.
pub fn risen(v: &str) -> Option<(u32, u32)> {
    let n: Vec<u32> = (0..NUMBERS).filter_map(|i| u32::from_str_radix(v.get(i * 8..i * 8 + 8)?, 16).ok()).collect();
    if n.len() < NUMBERS { return None; }
    unsafe { let h = OpenProcess(0x10_0000, 0, n[1]); if h != 0 { WaitForSingleObject(h, 5000); CloseHandle(h); } }
    s().place = Rect { l: n[2] as i32, t: n[3] as i32, r: n[4] as i32, b: n[5] as i32 };
    Some((n[0], n[6]))
}
/// How a program finds its arguments again: quotes around them, and a backslash before a quote is doubled.
pub fn quote(o: &mut Vec<u16>, a: &str) {
    if !o.is_empty() { o.push(32); }
    if !a.is_empty() && !a.contains([' ', '\t', '"']) { o.extend(a.encode_utf16()); return; }
    o.push(34);
    let mut back = 0;
    for c in a.encode_utf16() { if c == 92 { back += 1; } else { if c == 34 { o.extend(vec![92; back + 1]); } back = 0; } o.push(c); }
    o.extend(vec![92; back]);
    o.push(34);
}
/// The way back to the home screen if the next app ends before it shows anything: a command line that
/// is ready before the heap goes, and where the reason belongs in it.
static mut BACK: [u16; 8192] = [0; 8192];
static mut WHY: usize = 0;
#[allow(static_mut_refs)]
unsafe fn back(code: u32) -> H {
    if WHY == 0 { return 0; }
    for i in 0..8 { BACK[WHY + i] = b"0123456789abcdef"[(code >> (28 - 4 * i) & 15) as usize] as u16; }
    // once is enough
    WHY = 0;
    let i = Startup { size: 104, text: [0; 3], nums: [0; 8], show: 0, res: 0, more: 0, std: [0; 3] };
    let mut o = Started { process: 0, thread: 0, pid: 0, tid: 0 };
    if CreateProcessW(std::ptr::null(), BACK.as_mut_ptr(), 0, 0, 0, 0, 0, std::ptr::null(), &i, &mut o) == 0 { return 0; }
    CloseHandle(o.thread);
    one::give(o.process);
    AllowSetForegroundWindow(o.pid);
    o.process
}
/// Start the next process and hand the window over.
pub fn next(args: &[String]) -> ! {
    let t = s();
    super::sound::stop();
    let from = if t.shown { t.wnd } else { t.old };
    let exe = std::env::current_exe();
    if let Ok(p) = &exe {
        let mut l = vec![];
        quote(&mut l, &p.to_string_lossy());
        let mut a = args.iter();
        while let Some(x) = a.next() { if ["--open", "--adb-fds"].contains(&x.as_str()) { a.next(); } else { quote(&mut l, x); } }
        for x in ["--from", &from.to_string(), "--died", "00000000"] { quote(&mut l, x); }
        #[allow(static_mut_refs)]
        unsafe { if l.len() < BACK.len() { BACK[..l.len()].copy_from_slice(&l); BACK[l.len()] = 0; WHY = l.len() - 8; } }
    }
    let c = exe.and_then(|p| std::process::Command::new(p).args(args).args(["--from", &from.to_string()]).spawn());
    let c = match c { Ok(c) => c, Err(e) => { say(&[&tr!("Tinydroid can't start itself again: {0}", e)]); std::process::exit(1) } };
    use std::os::windows::io::IntoRawHandle;
    t.next = c.into_raw_handle() as H;
    one::give(t.next);
    one::let_go();
    super::handed_over();
    if t.shown { title(tr!("Tinydroid, opening...")); }
    unsafe {
        AllowSetForegroundWindow(GetProcessId(t.next));
        if !t.shown { TerminateProcess(GetCurrentProcess(), 0); }
        t.leaving = true;
        carry::rest();
        // the next one needs the memory more than we do
        super::mem::give_all();
        let mut left = 600;
        loop {
            messages();
            // the next one may have started another one in its place, so wait a little when it ends
            let r = MsgWaitForMultipleObjectsEx(if left == 600 { 1 } else { 0 }, &t.next, 100, 0x4ff, 4);
            if r == 0 && left == 600 {
                let mut c = 0;
                GetExitCodeProcess(t.next, &mut c);
                if c == 0 { left = 599; continue; }
                super::last_line(format_args!("the next app ended with {c:x} before it showed anything\n"));
                let h = back(c);
                if h == 0 { say(&[tr!("Tinydroid stopped because of an error."), crate::details()]); TerminateProcess(GetCurrentProcess(), 1); }
                CloseHandle(std::mem::replace(&mut t.next, h));
            }
            if left < 600 && r == 258 { left -= 1; if left == 0 { TerminateProcess(GetCurrentProcess(), 1); } }
        }
    }
}

// ---- installing: in a process of its own, because the dialog brings half of the Explorer along ----
fn data() -> String { std::env::var("TINYDROID_DATA").unwrap_or_default() }
fn picked(d: &str) -> String { format!("{d}\\data\\cache\\picked") }
/// Let the user choose a file.
pub fn pick(f: Option<String>) { take(&f.into_iter().collect::<Vec<_>>()) }
/// Show a file or a folder in the Explorer.
pub fn explore(p: &str) {
    use std::os::windows::process::CommandExt;
    let p = std::path::absolute(p).unwrap_or_else(|_| p.into()).to_string_lossy().replace('/', "\\");
    if p.contains('"') { return; }
    let e = format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()));
    let _ = std::process::Command::new(e).raw_arg(if std::path::Path::new(&p).is_dir() { format!("\"{p}\"") } else { format!("/select,\"{p}\"") }).spawn();
}
/// Bring files in, or ask for one if there are none.
fn take(f: &[String]) {
    let t = s();
    if t.helper != 0 { return; }
    let _ = std::fs::remove_file(picked(&data()));
    use std::os::windows::io::IntoRawHandle;
    match std::env::current_exe().and_then(|p| std::process::Command::new(p).args(["--pick", &data(), "--from", &t.wnd.to_string()]).args(f.iter().flat_map(|x| ["--app", x.as_str()])).spawn()) {
        Ok(c) => { let h = c.into_raw_handle() as H; unsafe { AllowSetForegroundWindow(GetProcessId(h)); } t.helper = h; }
        // a command line has room for 32767 characters
        Err(_) => t.asks.push(Ask::Say(if f.len() > 1 { tr!("Too many files at once. Drag in a few at a time, or the folder they are in.") } else { tr!("The file can't be opened.") }.into())),
    }
}
#[repr(C)] struct Dialog { size: u32, owner: H, inst: H, filter: *const u16, custom: usize, ncustom: u32, index: u32, file: *mut u16, nfile: u32, title: usize, ntitle: u32, dir: usize, head: *const u16, flags: u32, off: u16, ext: u16, def: usize, data: usize, hook: usize, tmpl: usize, r1: usize, r2: u32, ex: u32 }
/// Put a file or a folder of the computer into Download. Returns its name there.
fn keep(d: &str, f: &std::path::Path) -> std::io::Result<String> {
    fn copy(a: &std::path::Path, b: &std::path::Path) -> std::io::Result<()> {
        if !a.is_dir() { return std::fs::copy(a, b).map(|_| ()); }
        std::fs::create_dir_all(b)?;
        for e in std::fs::read_dir(a)? { let e = e?; copy(&e.path(), &b.join(e.file_name()))?; }
        Ok(())
    }
    let to = std::path::PathBuf::from(format!("{d}\\storage\\emulated\\0\\Download"));
    std::fs::create_dir_all(&to)?;
    let part = |x: Option<&std::ffi::OsStr>| x.map_or(String::new(), |x| x.to_string_lossy().into_owned());
    let (a, z) = if f.is_dir() { (part(f.file_name()), String::new()) } else { (part(f.file_stem()), f.extension().map_or(String::new(), |x| format!(".{}", x.to_string_lossy()))) };
    let mut n = format!("{a}{z}");
    let mut k = 1;
    while to.join(&n).exists() { n = format!("{a} ({k}){z}"); k += 1; }
    copy(f, &to.join(&n))?;
    Ok(n)
}
/// The helper's work. Copies an APK to the installed apps and anything else into Download, and writes down what came of it.
pub fn helper(d: &str, owner: H, files: &[String]) -> i32 {
    aware();
    let mut files = files.to_vec();
    if files.is_empty() {
        let p = far("comdlg32.dll", c"GetOpenFileNameW");
        if p == 0 { return 2; }
        let p: unsafe extern "system" fn(*mut Dialog) -> i32 = unsafe { std::mem::transmute(p) };
        // extensions of the Explorer come along with the dialog, and they are COM objects
        let c = far("ole32.dll", c"CoInitializeEx");
        if c != 0 { let c: unsafe extern "system" fn(usize, u32) -> i32 = unsafe { std::mem::transmute(c) }; unsafe { c(0, 2 | 4); } }
        let mut b = vec![0u16; 32768];
        let (filter, head) = (wide(&format!("{} (*.apk, *.xapk, *.apks, *.apkm, *.zip)\0*.apk;*.xapk;*.apks;*.apkm;*.zip\0{}\0*.*\0", tr!("Android apps"), tr!("All files"))), wide(tr!("Open APK")));
        let mut o: Dialog = unsafe { std::mem::zeroed() };
        o.size = std::mem::size_of::<Dialog>() as u32;
        o.owner = owner;
        o.filter = filter.as_ptr();
        o.file = b.as_mut_ptr();
        o.nfile = 32768;
        o.head = head.as_ptr();
        o.flags = 0x8_0000 | 0x1000 | 0x800 | 0x4 | 0x8;
        if unsafe { p(&mut o) } == 0 { return 3; }
        files.push(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]));
    }
    let tell = |x: &str| unsafe { MessageBoxW(owner, wide(x).as_ptr(), wide("Tinydroid").as_ptr(), 0x30); };
    let (mut app, mut kept) = (None, vec![]);
    for f in &files {
        let p = std::path::Path::new(f);
        let ext = p.extension().map_or(String::new(), |x| x.to_string_lossy().to_lowercase());
        let pack = crate::parts::archive(p);
        let ext = if pack { ext } else if ext == "apk" { ext } else { String::new() };
        if ext.is_empty() || p.is_dir() { match keep(d, p) { Ok(n) => kept.push(n), Err(e) => tell(&tr!("{0} can't be copied: {1}", f, e)) } continue; }
        let n: String = p.file_stem().map_or("app".into(), |x| x.to_string_lossy().chars().map(|c| if c.is_alphanumeric() || " ._-()".contains(c) { c } else { '_' }).collect::<String>());
        // an app that is there already is replaced once the new file has shown who signed it (Apps.arrive)
        let (mut n, mut k) = (n.trim().to_string(), 2);
        let place = |n: &str| format!("{d}\\data\\app\\{n}.{ext}");
        let same = std::fs::canonicalize(f).ok().is_some_and(|a| std::fs::canonicalize(place(&n)).ok() == Some(a));
        if !same { let b = n.clone(); while std::path::Path::new(&place(&n)).exists() { n = format!("{b}-{k}"); k += 1; } }
        let to = place(&n);
        // archives are only read once: another name for the same file does, where the disk has that
        if !same && !(pack && std::fs::hard_link(f, &to).is_ok()) && !super::fs::copy(f, &to) { tell(&tr!("The file can't be copied to {0}", format!("{d}\\data\\app"))); continue; }
        app = Some(format!("/data/app/{n}.{ext}"));
    }
    let r = match (app, kept.len()) { (Some(a), _) => a, (None, 0) => return 4, (None, 1) => format!("say {}", tr!("Copied to Downloads: {0}", kept[0])), (None, n) => format!("say {}", tr!("{0} {0|file|files} copied to Downloads", n)) };
    let _ = std::fs::write(picked(d), r);
    0
}
