//! Draws letters for the signs and for the numbers on the screen.

use fontdue::{Font, FontSettings};

pub struct Pen {
    bold: Font,
    medium: Font,
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}

impl Picture {
    pub fn new(w: usize, h: usize) -> Self {
        Picture { w, h, a: vec![0; w * h] }
    }
}

impl Pen {
    pub fn new() -> Self {
        let f = |b: &[u8]| Font::from_bytes(b, FontSettings::default()).expect("the built-in font is readable");
        Pen { bold: f(include_bytes!("../assets/sora-bold.ttf")), medium: f(include_bytes!("../assets/sora-medium.ttf")) }
    }

    pub fn width(&self, text: &str, px: f32, bold: bool) -> f32 {
        let f = if bold { &self.bold } else { &self.medium };
        text.chars().map(|c| f.metrics(c, px).advance_width).sum()
    }

    /// Calls `f` with every dot of the letters. `y` is the line the letters stand on.
    pub fn spots(&self, text: &str, mut x: f32, y: f32, px: f32, bold: bool, mut f: impl FnMut(i32, i32, u8)) {
        let font = if bold { &self.bold } else { &self.medium };
        for c in text.chars() {
            let (m, bits) = font.rasterize(c, px);
            for gy in 0..m.height {
                for gx in 0..m.width {
                    let a = bits[gy * m.width + gx];
                    if a > 0 {
                        f(x.round() as i32 + m.xmin + gx as i32, y.round() as i32 - m.ymin - m.height as i32 + gy as i32, a);
                    }
                }
            }
            x += m.advance_width;
        }
    }

    pub fn write(&self, to: &mut Picture, text: &str, x: f32, y: f32, px: f32, bold: bool) {
        self.spots(text, x, y, px, bold, |x, y, a| {
            if x >= 0 && y >= 0 && (x as usize) < to.w && (y as usize) < to.h {
                let d = &mut to.a[y as usize * to.w + x as usize];
                *d = (*d).max(a);
            }
        });
    }

    /// A neon sign: letters in red, the glow around them in green. A name starting with | is written downwards.
    pub fn sign(&self, name: &str, w: usize, h: usize) -> Vec<u8> {
        let mut p = Picture::new(w, h);
        if let Some(down) = name.strip_prefix('|') {
            // Drawn standing up and then laid on its side.
            let mut q = Picture::new(h, w);
            let n = down.chars().count() as f32;
            let step = (w as f32 - 60.0) / n;
            let px = (step * 1.12).min(h as f32 * 0.86);
            for (i, c) in down.chars().enumerate() {
                let s = c.to_string();
                let x = (h as f32 - self.width(&s, px, true)) * 0.5;
                self.write(&mut q, &s, x, 30.0 + (i as f32 + 0.5) * step + px * 0.36, px, true);
            }
            for y in 0..h {
                for x in 0..w {
                    p.a[y * w + x] = q.a[x * h + (h - 1 - y)];
                }
            }
        } else {
            let mut px = h as f32 * 0.66;
            px *= ((w as f32 - 130.0) / self.width(name, px, true)).min(1.0);
            self.write(&mut p, name, (w as f32 - self.width(name, px, true)) * 0.5, h as f32 * 0.5 + px * 0.36, px, true);
        }
        // A thin tube round the edge.
        let (m, t) = (14i32, 5i32);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let e = x.min(y).min(w as i32 - 1 - x).min(h as i32 - 1 - y);
                if (m..m + t).contains(&e) {
                    p.a[(y * w as i32 + x) as usize] = 200;
                }
            }
        }
        let mut glow: Vec<f32> = p.a.iter().map(|&v| v as f32).collect();
        for r in [9usize, 17] {
            for _ in 0..2 {
                glow = blur(&glow, w, h, r);
            }
        }
        p.a.iter().zip(&glow).flat_map(|(&a, &g)| [a, (g * 1.25).min(255.0) as u8, 0, 255]).collect()
    }
}

fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let pass = |v: &[f32], n: usize, stride: usize, lines: usize, jump: usize| {
        let mut out = vec![0.0; v.len()];
        for l in 0..lines {
            let at = |i: usize| l * jump + i * stride;
            let mut sum: f32 = (0..r.min(n)).map(|i| v[at(i)]).sum();
            for i in 0..n {
                if i + r < n {
                    sum += v[at(i + r)];
                }
                if i > r {
                    sum -= v[at(i - r - 1)];
                }
                out[at(i)] = sum / (2 * r + 1) as f32;
            }
        }
        out
    };
    let a = pass(v, w, 1, h, w);
    pass(&a, h, w, w, 1)
}
