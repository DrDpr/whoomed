//! The live icon, on the tray and on the window's taskbar button: the three biggest apps as pieces, or free RAM as a number.
//! It is drawn on whole pixels at the size it is shown, so Windows never has to shrink it.
use crate::icon;
use std::sync::Arc;
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::COLORREF, Graphics::Gdi::*},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Face {
    /// Biggest app first. `tall` is in STEPS of the icon's size, `solid` in twentieths.
    Apps { tall: [u8; 3], solid: [u8; 3] },
    /// Free RAM in tenths of a GB.
    Number(u16),
}
/// A pixel of the largest size drawn, so a change too small to see doesn't redraw.
const STEPS: f64 = 96.0;
/// The tallest a piece gets, as a part of the icon's size.
const TALLEST: f64 = 0.3;

/// Everything the picture depends on. The icon is redrawn only when this changes.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub face: Face,
    pub alert: bool,
    pub light_taskbar: bool,
    /// Pixels on a side in the tray.
    pub size: u32,
    /// The biggest app's own icon, as `icon::of` gives it. It sits in the gap while RAM is low.
    pub app: Option<Arc<Vec<u8>>>,
}

impl Look {
    pub fn number(free_mb: f64) -> Face {
        Face::Number((free_mb.max(0.0) / 102.4).round() as u16)
    }

    /// `top` is what the biggest apps hold, biggest first. The first piece grows with RAM in use, the others by their size beside it.
    /// The pieces turn solid one after another as RAM fills, and all are solid once it is low.
    pub fn apps(free_mb: f64, total_mb: f64, top: &[f64], alert: bool) -> Face {
        let used = (1.0 - free_mb / total_mb.max(1.0)).clamp(0.0, 1.0);
        let first = top.first().copied().unwrap_or(0.0).max(1.0);
        let part = |i: usize| (top.get(i).copied().unwrap_or(0.0) / first).clamp(0.0, 1.0);
        let lit = |i: usize| {
            let v = (used * 3.0 - i as f64).clamp(if i == 0 { 0.6 } else { 0.0 }, 1.0);
            if alert { 20 } else { ((0.2 + 0.8 * v) * 20.0).round() as u8 }
        };
        Face::Apps { tall: [0, 1, 2].map(|i| (TALLEST * used * part(i) * STEPS).round() as u8), solid: [0, 1, 2].map(lit) }
    }

    /// RGBA, `s` pixels on a side. `lift` moves the whole picture up, and `above` only the app's icon, for the moment RAM gets low.
    pub fn draw(&self, s: u32, lift: i32, above: i32) -> Vec<u8> {
        let plain = if self.light_taskbar { [23, 23, 24] } else { [255, 255, 255] };
        let ink = match (self.alert, self.light_taskbar) {
            (true, true) => [207, 46, 28],
            (true, false) => [255, 117, 100],
            _ => plain,
        };
        let mut c = Canvas::new(s as i32);
        match self.face {
            Face::Apps { tall, solid } => {
                c.pieces(tall, solid, ink, plain);
                if let Some(app) = &self.app { c.app(app, above) }
            }
            // Text that can't be drawn leaves the pieces' shape, never an empty icon.
            Face::Number(n) => match text(s as i32, &number(n)) {
                Some(alpha) => c.px.iter_mut().zip(alpha).for_each(|(p, a)| *p = over(ink, a as f64 / 255.0)),
                None => c.pieces([23, 12, 2], [20; 3], ink, ink),
            },
        }
        c.rgba(lift)
    }
}

/// "0.8", "1.6", "12". From 10 GB on the decimal says little and doesn't fit.
fn number(tenths: u16) -> String {
    if tenths < 100 { format!("{}.{}", tenths / 10, tenths % 10) } else { (tenths / 10).to_string() }
}

/// Red, green and blue already multiplied by how solid the pixel is, then that.
type Px = [f64; 4];
fn over(ink: [u8; 3], a: f64) -> Px {
    [ink[0] as f64 * a, ink[1] as f64 * a, ink[2] as f64 * a, a]
}

struct Canvas {
    s: i32,
    px: Vec<Px>,
}

/// One piece, seen from above and in front: a diamond with two sides under it.
struct Piece { x: f64, y: f64, half_w: f64, half_h: f64, deep: f64 }

impl Canvas {
    fn new(s: i32) -> Self {
        Self { s, px: vec![[0.0; 4]; (s * s) as usize] }
    }

    /// Left, back and right. The empty place in front is the page that's missing, and the edges round it make a W.
    fn pieces(&mut self, tall: [u8; 3], solid: [u8; 3], first: [u8; 3], rest: [u8; 3]) {
        let s = self.s as f64;
        // Small icons keep to whole pixels. From 40 up there is room for the exact shape with smooth edges.
        let (half_w, half_h, dx, dy, deep, top) = if self.s >= 40 {
            (0.235 * s, 0.15 * s, 0.25 * s, 0.17 * s, 0.13 * s, 0.11 * s)
        } else {
            let (w, gap, deep) = ((s / 4.0).floor(), (s / 18.0).round().max(1.0), (s * 0.17).round().max(2.0));
            let h = (w / 2.0).round().max(2.0);
            let left = s - (4.0 * h + 2.0 * gap + deep);
            (w, h, w, h + gap, deep, left - (left / 4.0).floor())
        };
        let (mid, back, down) = ((s / 2.0).floor(), top + half_h, (s * 0.1).round());
        for (i, x, y) in [(1, mid, back), (0, mid - dx, back + dy), (2, mid + dx, back + dy)] {
            let up = (tall[i] as f64 * s / STEPS).round();
            self.piece(Piece { x, y: y - up + down, half_w, half_h, deep: deep + up }, if i == 0 { first } else { rest }, solid[i] as f64 / 20.0);
        }
    }

    /// Hides what is behind it even where it is see-through itself.
    fn piece(&mut self, p: Piece, ink: [u8; 3], solid: f64) {
        let n = if self.s >= 40 { 4 } else { 1 };
        for y in 0..self.s { for x in 0..self.s {
            let (mut covered, mut lit) = (0, 0.0);
            for i in 0..n * n {
                let px = x as f64 + ((i % n) as f64 + 0.5) / n as f64 - p.x;
                let py = y as f64 + ((i / n) as f64 + 0.5) / n as f64 - p.y;
                let across = px.abs() / p.half_w;
                if across + py.abs() / p.half_h <= 1.001 {
                    (covered, lit) = (covered + 1, lit + 1.0);
                } else if py > 0.0 && across <= 1.0 && py - p.deep <= p.half_h * (1.0 - across) {
                    (covered, lit) = (covered + 1, lit + if px < 0.0 || n > 1 { 0.55 } else { 0.38 });
                }
            }
            if covered > 0 {
                let all = (n * n) as f64;
                self.put(x, y, covered as f64 / all, over(ink, solid * lit / all));
            }
        } }
    }

    /// Clears `hide` of what is there, then adds `new`.
    fn put(&mut self, x: i32, y: i32, hide: f64, new: Px) {
        let at = &mut self.px[(y * self.s + x) as usize];
        *at = std::array::from_fn(|i| at[i] * (1.0 - hide) + new[i]);
    }

    /// The app's icon in the gap, with a thin clear edge so it never runs into the pieces.
    fn app(&mut self, icon: &[u8], above: i32) {
        let w = (self.s as f64 * 0.5).round() as i32;
        let (small, edge) = (shrink(icon, w), (w as f64 * 0.09).round().max(1.0) as i32);
        let at = |x: i32, y: i32| if (0..w).contains(&x) && (0..w).contains(&y) { small[(y * w + x) as usize] } else { [0.0; 4] };
        let (left, top) = ((self.s - w) / 2, self.s - w - above);
        for y in -edge..w + edge { for x in -edge..w + edge {
            let (cx, cy) = (left + x, top + y);
            if !(0..self.s).contains(&cx) || !(0..self.s).contains(&cy) { continue }
            let near = (-edge..=edge).flat_map(|j| (-edge..=edge).map(move |i| (i, j))).map(|(i, j)| at(x + i, y + j)[3]).fold(0.0, f64::max);
            self.put(cx, cy, near, at(x, y));
        } }
    }

    fn rgba(&self, lift: i32) -> Vec<u8> {
        let mut out = vec![0u8; self.px.len() * 4];
        for (i, p) in self.px.iter().enumerate() {
            let row = i as i32 / self.s - lift;
            if p[3] > 0.0 && (0..self.s).contains(&row) {
                let at = ((row * self.s + i as i32 % self.s) * 4) as usize;
                for c in 0..3 { out[at + c] = (p[c] / p[3]).round().clamp(0.0, 255.0) as u8; }
                out[at + 3] = (p[3] * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        out
    }
}

/// An app's icon at `w` pixels on a side. Each new pixel is the average of the ones it covers.
fn shrink(icon: &[u8], w: i32) -> Vec<Px> {
    let from = icon::SIZE as f64 / w as f64;
    let part = |i: i32, at: i32| ((i + 1) as f64).min((at + 1) as f64 * from) - (i as f64).max(at as f64 * from);
    (0..w * w).map(|i| {
        let mut sum = [0.0; 4];
        for y in 0..icon::SIZE { for x in 0..icon::SIZE {
            let (across, down) = (part(x, i % w), part(y, i / w));
            if across > 0.0 && down > 0.0 {
                let p = &icon[((y * icon::SIZE + x) * 4) as usize..][..4];
                let new = over([p[0], p[1], p[2]], p[3] as f64 / 255.0);
                for c in 0..4 { sum[c] += new[c] * across * down / (from * from); }
            }
        } }
        sum
    }).collect()
}

/// Narrow, so the digits can stand tall. It comes with Windows 10 and 11; the other is for a PC without it.
const FONTS: [(PCWSTR, &str); 2] = [(w!("Bahnschrift SemiBold Condensed"), "Bahnschrift SemiBold Condensed"), (w!("Segoe UI"), "Segoe UI")];

fn text(s: i32, t: &str) -> Option<Vec<u8>> {
    FONTS.into_iter().find_map(|(face, name)| text_in(s, t, face, name))
}

/// White text on black, in the largest size whose ink fits, centered by that ink. How bright a pixel came out is how solid it is.
/// Nothing if the PC doesn't have the font: Windows would quietly use another.
fn text_in(s: i32, t: &str, face: PCWSTR, name: &str) -> Option<Vec<u8>> {
    let wide: Vec<u16> = t.encode_utf16().collect();
    let big = s * 3; // room around the text, so nothing is cut before it is measured
    let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: big, biHeight: -big, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut out = None;
    // SAFETY: every object made here is freed, and the pixels are used only while the bitmap that owns them is alive.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &head, DIB_RGB_COLORS, &mut bits, None, 0) else { let _ = DeleteDC(dc); return None };
        let old = SelectObject(dc, bitmap.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        for height in (6..=s + 10).rev() {
            let font = CreateFontW(-height, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, face);
            let before = SelectObject(dc, font.into());
            let mut got = [0u16; 64];
            let n = GetTextFaceW(dc, Some(&mut got)).max(0) as usize;
            let have = String::from_utf16_lossy(&got[..n.min(64)]).trim_end_matches('\0') == name;
            std::ptr::write_bytes(bits.cast::<u8>(), 0, (big * big * 4) as usize);
            let _ = TextOutW(dc, s, s / 2, &wide);
            let _ = GdiFlush();
            SelectObject(dc, before);
            let _ = DeleteObject(font.into());
            if !have { break }
            out = centered(std::slice::from_raw_parts(bits.cast::<[u8; 4]>(), (big * big) as usize), big, s);
            if out.is_some() { break }
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
    }
    out
}

/// The ink of a `big` picture in the middle of an `s` one, or nothing if it doesn't fit.
fn centered(px: &[[u8; 4]], big: i32, s: i32) -> Option<Vec<u8>> {
    let at = |x: i32, y: i32| px[(y * big + x) as usize][1];
    let ink = || (0..big * big).map(|i| (i % big, i / big)).filter(|&(x, y)| at(x, y) > 40);
    let (left, right) = (ink().map(|p| p.0).min()?, ink().map(|p| p.0).max()?);
    let (top, bottom) = (ink().map(|p| p.1).min()?, ink().map(|p| p.1).max()?);
    let (w, h) = (right - left + 1, bottom - top + 1);
    if w > s || h > s { return None }
    let (dx, dy) = ((s - w) / 2, (s - h) / 2);
    let mut out = vec![0u8; (s * s) as usize];
    for y in 0..h { for x in 0..w { out[((y + dy) * s + x + dx) as usize] = at(left + x, top + y); } }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SIZES: [u32; 9] = [16, 20, 24, 28, 30, 32, 40, 48, 64];
    const TOP: [f64; 3] = [4200.0, 2100.0, 500.0];
    fn look(face: Face, alert: bool) -> Look { Look { face, alert, light_taskbar: false, size: 32, app: None } }
    fn apps(free: f64, alert: bool) -> Look { look(Look::apps(free, 15661.0, &TOP, alert), alert) }
    fn blue() -> Option<Arc<Vec<u8>>> { Some(Arc::new([40, 90, 250, 255].repeat((icon::SIZE * icon::SIZE) as usize))) }
    fn is_red(p: &[u8]) -> bool { p[3] > 200 && p[0] > 100 && p[0] > p[1].saturating_add(40) }

    #[test]
    fn pieces_follow_the_apps_and_the_ram_in_use() {
        let Face::Apps { tall, solid } = apps(1600.0, false).face else { panic!() };
        assert!(tall[0] > tall[1] && tall[1] > tall[2] && tall[2] > 0, "{tall:?}");
        assert!(solid[0] == 20 && solid[1] == 20 && solid[2] < 20, "{solid:?}");
        assert_eq!(Look::apps(15661.0, 15661.0, &TOP, false), Face::Apps { tall: [0; 3], solid: [14, 4, 4] });
        assert_eq!(Look::apps(-5.0, 15661.0, &[], true), Face::Apps { tall: [0; 3], solid: [20; 3] }, "no apps read yet");
    }

    #[test]
    fn only_the_biggest_piece_turns_red() {
        for s in SIZES {
            let half = s as usize / 2;
            let low = apps(700.0, true).draw(s, 0, 0);
            let red: Vec<usize> = low.chunks_exact(4).enumerate().filter(|(_, p)| is_red(p)).map(|(i, _)| i % s as usize).collect();
            assert!(red.len() > (s * s / 20) as usize && red.iter().all(|x| *x < half), "red on the left at {s}");
            assert!(!apps(1600.0, false).draw(s, 0, 0).chunks_exact(4).any(is_red));
        }
    }

    #[test]
    fn the_app_lands_in_the_gap() {
        for s in SIZES {
            let l = Look { app: blue(), ..apps(700.0, true) };
            let is_blue = |px: &[u8], x: u32, y: u32| px[((y * s + x) * 4) as usize..][..4] == [40, 90, 250, 255];
            let there = l.draw(s, 0, 0);
            assert!(is_blue(&there, s / 2, s - 2) && !is_blue(&there, s / 2, s / 4), "in front at {s}");
            assert!(there.chunks_exact(4).any(is_red), "the biggest piece still shows at {s}");
            assert!(!is_blue(&l.draw(s, 0, s as i32 / 2), s / 2, s - 2), "still falling at {s}");
        }
        let clear = shrink(&[0; (icon::SIZE * icon::SIZE * 4) as usize], 8);
        assert!(clear.iter().all(|p| p[3] == 0.0));
    }

    #[test]
    fn numbers_read_like_the_window_does() {
        let said = |mb| match Look::number(mb) { Face::Number(n) => number(n), _ => panic!() };
        assert_eq!([783.0, 1024.0, 1623.0, 10137.0, 10240.0, 12900.0].map(said), ["0.8", "1.0", "1.6", "9.9", "10", "12"]);
    }

    /// Set WHOOMED_SHOTS to a folder to also save each one as raw RGBA.
    #[test]
    fn every_picture_has_ink_inside_its_edges_at_every_size() {
        let explorer = icon::of("explorer").map(Arc::new);
        for s in SIZES {
            let n = |mb| look(Look::number(mb), false);
            for (name, l) in [("idle", apps(9000.0, false)), ("busy", apps(2400.0, false)), ("low", Look { app: explorer.clone(), ..apps(700.0, true) }), ("1.6", n(1623.0)), ("0.8", n(800.0)), ("12", n(12900.0))] {
                let px = l.draw(s, 0, 0);
                assert_eq!(px.len(), (s * s * 4) as usize);
                assert!(px.chunks_exact(4).filter(|p| p[3] > 120).count() as u32 > s * s / 12, "{name} at {s} is faint");
                if let Some(dir) = std::env::var_os("WHOOMED_SHOTS") { std::fs::write(std::path::Path::new(&dir).join(format!("{name}-{s}.rgba")), &px).unwrap(); }
            }
        }
        for lift in [-40, -6, 0, 6, 40] { assert_eq!(Look { app: blue(), ..apps(900.0, true) }.draw(32, lift, lift).len(), 32 * 32 * 4); }
    }

    #[test]
    fn a_missing_font_is_noticed_and_the_other_one_works() {
        assert!(text_in(16, "1.6", w!("No Such Font"), "No Such Font").is_none());
        assert!(text_in(16, "1.6", FONTS[1].0, FONTS[1].1).is_some());
        assert!(text_in(16, "1.6", FONTS[0].0, FONTS[0].1).is_some());
    }

    #[test]
    fn small_changes_do_not_redraw() {
        assert_eq!(apps(1600.0, false), apps(1610.0, false));
        assert_eq!(Look::number(1600.0), Look::number(1610.0));
        assert_ne!(apps(1600.0, false), apps(700.0, true));
    }
}
