//! The menu, the numbers during a test and the result page. Drawn on the processor and laid over the 3D picture.

use crate::score::{Outcome, Round};
use crate::text::Pen;

/// A picture with see-through parts. Places are given for a 1920x1080 screen and scaled to the real one.
pub struct Canvas<'a> {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    k: f32,
    pen: &'a Pen,
}

type Color = [f32; 4];
pub const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
const SOFT: Color = [0.75, 0.75, 0.84, 1.0];
const DIM: Color = [0.55, 0.55, 0.66, 1.0];
const PINK: Color = [1.0, 0.33, 0.66, 1.0];
const VIOLET: Color = [0.58, 0.42, 1.0, 1.0];
const BLUE: Color = [0.3, 0.78, 1.0, 1.0];
const GREEN: Color = [0.35, 0.92, 0.6, 1.0];
const RED: Color = [1.0, 0.42, 0.42, 1.0];
const PANEL: Color = [0.035, 0.03, 0.06, 0.84];
const LINE: Color = [1.0, 1.0, 1.0, 0.09];

pub fn scale(w: u32, h: u32) -> f32 {
    (w as f32 / 1920.0).min(h as f32 / 1080.0)
}

impl<'a> Canvas<'a> {
    /// `w` and `h` are in 1920x1080 measures.
    pub fn new(pen: &'a Pen, w: f32, h: f32, k: f32) -> Self {
        let (w, h) = (((w * k).round() as usize).max(1), ((h * k).round() as usize).max(1));
        Canvas { w, h, px: vec![0; w * h * 4], k, pen }
    }

    fn dot(&mut self, x: usize, y: usize, c: Color, cover: f32) {
        let a = c[3] * cover;
        let p = &mut self.px[(y * self.w + x) * 4..][..4];
        for i in 0..3 {
            p[i] = (c[i] * a * 255.0 + p[i] as f32 * (1.0 - a) + 0.5) as u8;
        }
        p[3] = (a * 255.0 + p[3] as f32 * (1.0 - a) + 0.5) as u8;
    }

    /// `to` is the colour on the right side.
    pub fn sweep(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, to: Color) {
        let k = self.k;
        let (x, y, w, h) = (x * k, y * k, w * k, h * k);
        let r = (r * k).min(w * 0.5).min(h * 0.5);
        for py in (y.floor().max(0.0) as usize)..((y + h).ceil().max(0.0) as usize).min(self.h) {
            for px in (x.floor().max(0.0) as usize)..((x + w).ceil().max(0.0) as usize).min(self.w) {
                let (cx, cy) = (px as f32 + 0.5 - x - w * 0.5, py as f32 + 0.5 - y - h * 0.5);
                let (dx, dy) = (cx.abs() - w * 0.5 + r, cy.abs() - h * 0.5 + r);
                let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let t = ((px as f32 + 0.5 - x) / w).clamp(0.0, 1.0);
                    self.dot(px, py, [0, 1, 2, 3].map(|i| c[i] + (to[i] - c[i]) * t), cover);
                }
            }
        }
    }

    pub fn block(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.sweep(x, y, w, h, r, c, c);
    }

    pub fn width(&self, t: &str, size: f32, bold: bool) -> f32 {
        self.pen.width(t, size * self.k, bold) / self.k
    }

    pub fn text(&mut self, t: &str, x: f32, y: f32, size: f32, bold: bool, c: Color) {
        let mut spots = Vec::new();
        self.pen.spots(t, x * self.k, y * self.k, size * self.k, bold, |x, y, a| spots.push((x, y, a)));
        for (x, y, a) in spots {
            if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
                self.dot(x as usize, y as usize, c, a as f32 / 255.0);
            }
        }
    }

    pub fn right(&mut self, t: &str, x: f32, y: f32, size: f32, bold: bool, c: Color) {
        let w = self.width(t, size, bold);
        self.text(t, x - w, y, size, bold, c);
    }

    /// A text that never gets wider than `max`.
    pub fn fit(&mut self, t: &str, x: f32, y: f32, size: f32, bold: bool, c: Color, max: f32) {
        let mut t = t.to_string();
        if self.width(&t, size, bold) > max {
            while !t.is_empty() && self.width(&format!("{t}..."), size, bold) > max {
                t.pop();
            }
            t.push_str("...");
        }
        self.text(&t, x, y, size, bold, c);
    }

    /// A line through values from left to right, with a soft area below it.
    pub fn graph(&mut self, v: &[f32], top: f32, x: f32, y: f32, w: f32, h: f32, c: Color) {
        if v.len() < 2 || top <= 0.0 {
            return;
        }
        let k = self.k;
        let (x0, y0, wp, hp) = (x * k, y * k, w * k, h * k);
        let at = |px: f32| {
            let f = (px / wp).clamp(0.0, 1.0) * (v.len() - 1) as f32;
            let i = (f as usize).min(v.len() - 2);
            let val = v[i] + (v[i + 1] - v[i]) * (f - i as f32);
            y0 + hp * (1.0 - (val / top).clamp(0.0, 1.0))
        };
        let thick = (1.3 * k).max(0.8);
        for col in 0..wp as usize {
            let (a, b) = (at(col as f32), at(col as f32 + 1.0));
            let (lo, hi) = (a.min(b) - thick, a.max(b) + thick);
            for py in (lo.floor().max(0.0) as usize)..(((y0 + hp) as usize) + 1).min(self.h) {
                let p = py as f32 + 0.5;
                let line = ((p - lo + 0.5).min(hi - p + 0.5)).clamp(0.0, 1.0);
                let area = if p > hi { 0.22 * (1.0 - (p - y0) / hp).max(0.0) + 0.03 } else { 0.0 };
                let px = x0 as usize + col;
                if px < self.w && line.max(area) > 0.0 {
                    self.dot(px, py, c, line.max(area));
                }
            }
        }
    }

    fn logo(&mut self, x: f32, y: f32) {
        self.text("ASTRAL", x, y, 46.0, true, WHITE);
        let w = self.width("ASTRAL ", 46.0, true);
        self.text("CITY", x + w, y, 46.0, true, PINK);
    }
}

/// Full numbers with thin spaces between the thousands.
pub fn number(v: f64) -> String {
    let s = format!("{:.0}", v.max(0.0));
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub struct Item {
    pub name: &'static str,
    /// Empty for a button.
    pub value: String,
}

pub struct MenuPage<'a> {
    pub items: &'a [Item],
    pub at: usize,
    pub about: &'a str,
    pub card: &'a str,
    pub processor: &'a str,
    pub ram: String,
    pub last: Option<&'a Outcome>,
}

pub const MENU_W: f32 = 700.0;
const ITEM_Y: f32 = 214.0;
const ITEM_H: f32 = 62.0;

/// Which line the mouse is on, from a place in 1920x1080 measures.
pub fn menu_hit(x: f32, y: f32, items: usize) -> Option<usize> {
    let i = ((y - ITEM_Y) / ITEM_H).floor();
    ((70.0..MENU_W - 40.0).contains(&x) && i >= 0.0 && (i as usize) < items).then_some(i as usize)
}

pub fn menu(pen: &Pen, k: f32, height: f32, m: &MenuPage) -> (usize, usize, Vec<u8>) {
    let mut c = Canvas::new(pen, MENU_W, height, k);
    c.block(0.0, 0.0, MENU_W, height, 0.0, PANEL);
    c.sweep(MENU_W - 2.0, 0.0, 2.0, height, 0.0, [1.0, 0.33, 0.66, 0.5], [1.0, 0.33, 0.66, 0.5]);
    c.logo(70.0, 120.0);
    c.text("Game benchmark", 72.0, 158.0, 20.0, false, SOFT);
    for (i, it) in m.items.iter().enumerate() {
        let y = ITEM_Y + i as f32 * ITEM_H;
        let on = i == m.at;
        if on && it.value.is_empty() {
            c.sweep(58.0, y + 4.0, MENU_W - 100.0, ITEM_H - 8.0, 14.0, [0.93, 0.22, 0.55, 0.95], [0.45, 0.3, 0.98, 0.95]);
        } else if on {
            c.block(58.0, y + 4.0, MENU_W - 100.0, ITEM_H - 8.0, 14.0, [1.0, 1.0, 1.0, 0.1]);
        }
        c.text(it.name, 80.0, y + 39.0, 24.0, on, if on { WHITE } else { SOFT });
        if !it.value.is_empty() {
            let right = MENU_W - 66.0;
            c.right(">", right, y + 39.0, 22.0, true, if on { PINK } else { DIM });
            c.right(&it.value, right - 28.0, y + 39.0, 22.0, false, WHITE);
            let w = c.width(&it.value, 22.0, false);
            c.right("<", right - 40.0 - w, y + 39.0, 22.0, true, if on { PINK } else { DIM });
        }
    }
    let y = ITEM_Y + m.items.len() as f32 * ITEM_H + 34.0;
    for (i, l) in m.about.lines().enumerate() {
        c.fit(l, 80.0, y + i as f32 * 27.0, 18.0, false, SOFT, MENU_W - 140.0);
    }
    let y = height - 176.0;
    c.block(70.0, y - 26.0, MENU_W - 130.0, 1.0, 0.0, LINE);
    if let Some(o) = m.last {
        c.text("Latest score", 80.0, y + 8.0, 17.0, false, DIM);
        c.right(&format!("{}  ({})", number(o.points.total), o.preset), MENU_W - 66.0, y + 8.0, 18.0, true, WHITE);
    }
    for (i, (n, v)) in [("Graphics card", m.card), ("Processor", m.processor), ("Memory", m.ram.as_str())].into_iter().enumerate() {
        let y = y + 40.0 + i as f32 * 28.0;
        c.text(n, 80.0, y, 17.0, false, DIM);
        c.fit(v, 230.0, y, 17.0, false, SOFT, MENU_W - 300.0);
    }
    c.text("Arrows and Enter, or the mouse. Esc closes.", 80.0, height - 30.0, 15.0, false, DIM);
    (c.w, c.h, c.px)
}

pub struct Live<'a> {
    pub name: &'a str,
    pub detail: String,
    /// 0 to 1.
    pub done: f32,
    pub fps: f64,
    pub low: f64,
    pub high: f64,
    /// Time per frame, newest last.
    pub ms: &'a [f32],
    pub unit: &'a str,
}

pub const HUD_W: f32 = 430.0;
pub const HUD_H: f32 = 212.0;

pub fn hud(pen: &Pen, k: f32, l: &Live) -> (usize, usize, Vec<u8>) {
    let mut c = Canvas::new(pen, HUD_W, HUD_H, k);
    c.block(0.0, 0.0, HUD_W, HUD_H, 18.0, [0.035, 0.03, 0.06, 0.72]);
    c.text(l.name, 24.0, 36.0, 19.0, true, WHITE);
    c.right(&l.detail, HUD_W - 24.0, 36.0, 16.0, false, SOFT);
    let n = if l.unit.is_empty() { "Measuring".into() } else if l.fps >= 100.0 { format!("{:.0}", l.fps) } else { format!("{:.1}", l.fps) };
    c.text(&n, 22.0, 100.0, 54.0, true, WHITE);
    let w = c.width(&n, 54.0, true);
    c.text(l.unit, 32.0 + w, 100.0, 20.0, false, SOFT);
    if l.high > 0.0 {
        c.right(&format!("Min {:.0}", l.low), HUD_W - 24.0, 74.0, 17.0, false, SOFT);
        c.right(&format!("Max {:.0}", l.high), HUD_W - 24.0, 100.0, 17.0, false, SOFT);
    }
    let top = l.ms.iter().copied().fold(1.0f32, f32::max) * 1.15;
    c.graph(l.ms, top, 24.0, 118.0, HUD_W - 48.0, 58.0, BLUE);
    c.block(24.0, 188.0, HUD_W - 48.0, 5.0, 2.5, [1.0, 1.0, 1.0, 0.14]);
    c.sweep(24.0, 188.0, ((HUD_W - 48.0) * l.done.clamp(0.0, 1.0)).max(5.0), 5.0, 2.5, PINK, VIOLET);
    (c.w, c.h, c.px)
}

/// One short message in the middle, such as "Loading".
pub fn message(pen: &Pen, k: f32, title: &str, text: &str) -> (usize, usize, Vec<u8>) {
    let mut c = Canvas::new(pen, 900.0, 170.0, k);
    c.block(0.0, 0.0, 900.0, 170.0, 24.0, PANEL);
    let w = c.width(title, 36.0, true);
    c.text(title, 450.0 - w * 0.5, 78.0, 36.0, true, WHITE);
    let w = c.width(text, 20.0, false);
    c.text(text, 450.0 - w * 0.5, 122.0, 20.0, false, SOFT);
    (c.w, c.h, c.px)
}

fn verdict(now: &Outcome, old: &Outcome, f: impl Fn(&Round) -> f64) -> (String, Color) {
    match now.against(old, f) {
        Some(d) if d.certain => (format!("{:+.1} %", d.percent), if d.percent > 0.0 { GREEN } else { RED }),
        _ => ("No certain difference".into(), DIM),
    }
}

pub fn results(pen: &Pen, k: f32, o: &Outcome, old: Option<&Outcome>, ms: &[f32]) -> (usize, usize, Vec<u8>) {
    let (w, h) = (1560.0, 960.0);
    let mut c = Canvas::new(pen, w, h, k);
    c.block(0.0, 0.0, w, h, 30.0, [0.035, 0.03, 0.06, 0.9]);
    c.logo(60.0, 92.0);
    let rt = if o.ray_tracing { "ray tracing" } else { "no ray tracing" };
    c.right(&format!("{}, {} x {}, {rt}", o.preset, o.width, o.height), w - 60.0, 72.0, 20.0, false, SOFT);
    c.right(&format!("{}{} runs, {}", if o.label.is_empty() { String::new() } else { format!("{}, ", o.label) }, o.rounds.len(), o.api), w - 60.0, 100.0, 18.0, false, DIM);

    // Score.
    c.sweep(60.0, 130.0, 560.0, 230.0, 24.0, [0.93, 0.22, 0.55, 0.9], [0.42, 0.28, 0.95, 0.9]);
    c.text("Score", 92.0, 176.0, 22.0, false, WHITE);
    c.text(&number(o.points.total), 86.0, 286.0, 112.0, true, WHITE);
    if let Some(old) = old {
        let (t, _) = verdict(o, old, |r| r.points().total);
        let from = if old.label == "Before" { "before" } else { "the earlier result" };
        c.fit(&format!("{t} against {from} ({})", number(old.points.total)), 92.0, 332.0, 19.0, true, WHITE, 500.0);
    } else {
        c.text("Run it again later to compare.", 92.0, 332.0, 19.0, false, WHITE);
    }

    // Parts.
    let parts: [(&str, f64, String, fn(&Round) -> f64); 4] = [
        ("Graphics", o.points.graphics, format!("{:.1} and {:.1} FPS", o.middle(|r| r.graphics1.average), o.middle(|r| r.graphics2.average)), |r| r.points().graphics),
        ("Processor", o.points.cpu, format!("{:.0} physics steps/s", o.middle(|r| r.cpu)), |r| r.cpu),
        ("Memory", o.points.memory, format!("{:.1} GB/s, {:.0} ns", o.middle(|r| r.memory.gb_per_second), o.middle(|r| r.memory.nanoseconds)), |r| r.memory.gb_per_second),
        ("Combined", o.points.combined, format!("{:.1} FPS", o.middle(|r| r.combined.average)), |r| r.combined.average),
    ];
    for (i, (n, p, d, f)) in parts.into_iter().enumerate() {
        let (x, y) = (644.0 + (i % 2) as f32 * 436.0, 130.0 + (i / 2) as f32 * 121.0);
        c.block(x, y, 420.0, 109.0, 18.0, [1.0, 1.0, 1.0, 0.06]);
        c.text(n, x + 24.0, y + 38.0, 19.0, false, SOFT);
        c.right(&number(p), x + 396.0, y + 44.0, 32.0, true, WHITE);
        c.text(&d, x + 24.0, y + 82.0, 17.0, false, DIM);
        if let Some(old) = old {
            let (t, col) = verdict(o, old, f);
            c.right(if t.starts_with('N') { "No certain diff." } else { &t }, x + 396.0, y + 82.0, 17.0, true, col);
        }
    }

    // All numbers.
    let cols = [(60.0, "Test"), (560.0, "Average"), (730.0, "1% low"), (900.0, "0.1% low"), (1050.0, "Min"), (1190.0, "Max")];
    let y = 412.0;
    c.text(cols[0].1, cols[0].0 + 10.0, y, 17.0, false, DIM);
    for (x, t) in &cols[1..] {
        c.right(t, *x, y, 17.0, false, DIM);
    }
    if old.is_some() {
        c.right("Average, change", w - 70.0, y, 17.0, false, DIM);
    }
    let rows: [(&str, fn(&Round) -> crate::stats::Pass); 3] = [("Graphics test 1: Shootout", |r| r.graphics1), ("Graphics test 2: Fire and water", |r| r.graphics2), ("Combined test: Everything at once", |r| r.combined)];
    for (i, (n, f)) in rows.into_iter().enumerate() {
        let y = 424.0 + i as f32 * 52.0;
        c.block(60.0, y, w - 120.0, 44.0, 10.0, [1.0, 1.0, 1.0, 0.04]);
        c.text(n, 80.0, y + 29.0, 19.0, false, WHITE);
        let v: [f64; 5] = [o.middle(|r| f(r).average), o.middle(|r| f(r).low1), o.middle(|r| f(r).low01), o.middle(|r| f(r).slowest), o.middle(|r| f(r).fastest)];
        for (j, v) in v.into_iter().enumerate() {
            c.right(&format!("{v:.1}"), cols[j + 1].0, y + 29.0, 19.0, j == 0, if j == 0 { WHITE } else { SOFT });
        }
        if let Some(old) = old {
            let (t, col) = verdict(o, old, |r| f(r).average);
            c.right(&t, w - 80.0, y + 29.0, 18.0, true, col);
        }
    }

    // Time per frame.
    let y = 604.0;
    c.text("Time per frame, graphics test 1 (lower and smoother is better)", 70.0, y + 10.0, 17.0, false, DIM);
    c.block(60.0, y + 24.0, w - 120.0, 180.0, 14.0, [1.0, 1.0, 1.0, 0.04]);
    let mut sorted = ms.to_vec();
    sorted.sort_by(f32::total_cmp);
    let top = sorted.get(sorted.len().saturating_sub(1 + sorted.len() / 200)).copied().unwrap_or(1.0) * 1.25;
    c.graph(ms, top, 72.0, y + 32.0, w - 144.0, 164.0, BLUE);
    c.right(&format!("{top:.1} ms"), w - 76.0, y + 50.0, 15.0, false, SOFT);

    for (i, (n, v)) in [("Graphics card", o.graphics_card.clone()), ("Processor", o.processor.clone()), ("Memory", format!("{:.0} GB", o.ram_gb))].into_iter().enumerate() {
        let y = 848.0 + i as f32 * 27.0;
        c.text(n, 70.0, y, 17.0, false, DIM);
        c.fit(&v, 220.0, y, 17.0, false, SOFT, 620.0);
    }
    c.right("Scores only compare with Astral City, the same version and the same settings.", w - 70.0, 875.0, 16.0, false, DIM);
    c.right("Enter: back to the menu     Esc: close", w - 70.0, 902.0, 17.0, true, SOFT);
    (c.w, c.h, c.px)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::tests::outcome;

    #[test]
    fn pages_can_be_drawn_on_small_and_big_screens() {
        let pen = Pen::new();
        let (a, b) = (outcome("Before", 1, [1.0, 1.01, 0.99]), outcome("After", 2, [1.1, 1.11, 1.09]));
        for (w, h) in [(640, 360), (1280, 1024), (3840, 2160), (3440, 1440)] {
            let k = scale(w, h);
            let (pw, ph, px) = results(&pen, k, &b, Some(&a), &[5.0, 6.0, 30.0, 5.0]);
            assert!(pw as u32 <= w && ph as u32 <= h && px.len() == pw * ph * 4);
            results(&pen, k, &b, None, &[]);
        }
    }

    #[test]
    fn numbers_are_grouped() {
        assert_eq!(number(12345.4), "12 345");
        assert_eq!(number(999.6), "1 000");
        assert_eq!(number(7.0), "7");
    }

    #[test]
    fn the_mouse_finds_the_right_line() {
        assert_eq!(menu_hit(100.0, ITEM_Y + 1.0, 3), Some(0));
        assert_eq!(menu_hit(100.0, ITEM_Y + ITEM_H * 2.5, 3), Some(2));
        assert_eq!(menu_hit(100.0, ITEM_Y + ITEM_H * 3.1, 3), None);
        assert_eq!(menu_hit(900.0, ITEM_Y + 1.0, 3), None);
    }
}
