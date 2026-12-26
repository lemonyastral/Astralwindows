//! Reads city.pack: the models and pictures made by `tools/pack.py`.

use crate::mesh::{Mesh, Vertex};
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;

/// Materials from the pack come after the ones made by code.
pub const FIRST: u32 = 100;

#[derive(Deserialize)]
struct Head {
    materials: Vec<Material>,
    textures: Vec<Texture>,
    meshes: Vec<Shape>,
    sky: SkyHead,
}

#[derive(Deserialize)]
struct SkyHead {
    size: [u32; 2],
    sun: [f32; 2],
    at: usize,
}

/// A photographed sky: width, height, where the sun is (part of the width, degrees above the horizon) and the picture.
pub struct Sky<'a> {
    pub size: [u32; 2],
    pub sun: [f32; 2],
    pub data: &'a [u8],
}

#[derive(Deserialize)]
struct Material {
    tex: i32,
    color: [f32; 3],
    rough: f32,
    metal: f32,
    kind: u32,
    bump: f32,
    glow: f32,
}

#[derive(Deserialize)]
struct Texture {
    size: usize,
    a: (usize, usize),
    b: (usize, usize),
    h: Option<(usize, usize)>,
    m: Option<(usize, usize)>,
}

#[derive(Deserialize)]
struct Shape {
    name: String,
    nv: usize,
    ni: usize,
    v: usize,
    i: usize,
    grip: Option<[f32; 3]>,
    left: Option<f32>,
    bays: Option<i32>,
    floors: Option<i32>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GpuMaterial {
    color: [f32; 3],
    rough: f32,
    metal: f32,
    bump: f32,
    glow: f32,
    kind: u32,
    tex: i32,
    pad: [i32; 3],
}

pub struct Pack {
    data: Vec<u8>,
    base: usize,
    head: Head,
    names: HashMap<String, usize>,
}

fn places() -> Vec<PathBuf> {
    let mut v = Vec::new();
    v.extend(std::env::var_os("CITY_PACK").map(PathBuf::from));
    if let Ok(e) = std::env::current_exe() {
        v.extend(e.parent().map(|d| d.join("city.pack")));
    }
    v
}

impl Pack {
    pub fn load() -> Result<Pack, String> {
        let path = places().into_iter().find(|p| p.is_file()).ok_or("city.pack is missing. It must be in the same folder as the program.")?;
        Self::read(std::fs::read(&path).map_err(|e| format!("city.pack could not be read: {e}"))?)
    }

    fn read(data: Vec<u8>) -> Result<Pack, String> {
        let bad = "city.pack is damaged. Download it again.";
        if data.len() < 8 || &data[..4] != b"CITY" {
            return Err(bad.into());
        }
        let n = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
        let base = 8usize.checked_add(n).ok_or(bad)?;
        let head: Head = serde_json::from_slice(data.get(8..base).ok_or(bad)?).map_err(|_| bad)?;
        let room = data.len() - base;
        let fits = |a: usize, n: usize| a.checked_add(n).is_some_and(|e| e <= room);
        let ok = head.meshes.iter().all(|m| fits(m.v, m.nv.saturating_mul(28)) && fits(m.i, m.ni.saturating_mul(4)))
            && head.textures.iter().all(|t| [Some(t.a), Some(t.b), t.h, t.m].iter().flatten().all(|r| fits(r.0, r.1)));
        let sky = (head.sky.size[0] as usize).saturating_mul(head.sky.size[1] as usize).saturating_mul(8);
        if !ok || !fits(head.sky.at, sky) {
            return Err(bad.into());
        }
        let names = head.meshes.iter().enumerate().map(|(i, m)| (m.name.clone(), i)).collect();
        Ok(Pack { data, base, head, names })
    }

    fn shape(&self, name: &str) -> Result<&Shape, String> {
        self.names.get(name).map(|&i| &self.head.meshes[i]).ok_or(format!("city.pack does not belong to this version ({name} is missing)"))
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub fn mesh(&self, name: &str) -> Result<Mesh, String> {
        let s = self.shape(name)?;
        let v = &self.data[self.base + s.v..][..s.nv * 28];
        let f = |b: &[u8], i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let n = |b: &[u8], i: usize| i16::from_le_bytes([b[i], b[i + 1]]) as f32 / 32767.0;
        let v = v
            .chunks_exact(28)
            .map(|b| Vertex {
                pos: [f(b, 0), f(b, 4), f(b, 8)],
                normal: [n(b, 12), n(b, 14), n(b, 16)],
                mat: FIRST + u16::from_le_bytes([b[18], b[19]]) as u32,
                pad: 0.0,
                uv: [f(b, 20), f(b, 24)],
                pad2: [0.0; 2],
            })
            .collect();
        let i: Vec<u32> = self.data[self.base + s.i..][..s.ni * 4].chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        if i.iter().any(|&k| k as usize >= s.nv) {
            return Err("city.pack is damaged. Download it again.".into());
        }
        Ok(Mesh { v, i })
    }

    pub fn grip(&self, name: &str) -> Result<[f32; 3], String> {
        self.shape(name)?.grip.ok_or(format!("{name} has no grip"))
    }

    /// Where the first bay starts, how many bays and how many floors.
    pub fn plan(&self, name: &str) -> Result<(f32, i32, i32), String> {
        let s = self.shape(name)?;
        Ok((s.left.unwrap_or(0.0), s.bays.unwrap_or(1), s.floors.unwrap_or(1)))
    }

    pub fn sky(&self) -> Sky<'_> {
        let s = &self.head.sky;
        Sky { size: s.size, sun: s.sun, data: &self.data[self.base + s.at..][..(s.size[0] * s.size[1]) as usize * 8] }
    }

    /// Pictures of at most 1024 pixels have their own place, so they do not take the memory of the big ones.
    fn place(&self, tex: i32) -> (i32, i32) {
        if tex < 0 {
            return (tex, 0);
        }
        let small = self.is_small(tex as usize);
        ((0..tex as usize).filter(|&i| self.is_small(i) == small).count() as i32, small as i32)
    }

    fn is_small(&self, i: usize) -> bool {
        self.head.textures[i].size <= 1024
    }

    pub fn materials(&self) -> Vec<GpuMaterial> {
        self.head
            .materials
            .iter()
            .map(|m| (m, self.place(m.tex)))
            .map(|(m, (tex, small))| GpuMaterial { color: m.color, rough: m.rough, metal: m.metal, bump: m.bump, glow: m.glow, kind: m.kind, tex, pad: [small, 0, 0] })
            .collect()
    }

    /// The numbers of the big or the small pictures.
    pub fn textures(&self, small: bool) -> Vec<usize> {
        (0..self.head.textures.len()).filter(|&i| self.is_small(i) == small).collect()
    }

    /// One picture as colour + height and bumps + roughness + metal, `size` pixels wide.
    pub fn texture(&self, i: usize, size: usize) -> Result<[Vec<u8>; 2], String> {
        let t = &self.head.textures[i];
        let get = |r: (usize, usize), gray: bool| -> Result<Vec<u8>, String> {
            use zune_core::{colorspace::ColorSpace, options::DecoderOptions};
            let o = DecoderOptions::default().jpeg_set_out_colorspace(if gray { ColorSpace::Luma } else { ColorSpace::RGB });
            let mut d = zune_jpeg::JpegDecoder::new_with_options(&self.data[self.base + r.0..][..r.1], o);
            let px = d.decode().map_err(|e| format!("A picture in city.pack is damaged: {e:?}"))?;
            if px.len() != t.size * t.size * if gray { 1 } else { 3 } {
                return Err("A picture in city.pack has the wrong size".into());
            }
            Ok(px)
        };
        let (a, b) = (get(t.a, false)?, get(t.b, false)?);
        let h = t.h.map(|r| get(r, true)).transpose()?;
        let m = t.m.map(|r| get(r, true)).transpose()?;
        let mix = |c: &[u8], x: &Option<Vec<u8>>, none: u8| -> Vec<u8> { c.chunks_exact(3).enumerate().flat_map(|(i, p)| [p[0], p[1], p[2], x.as_ref().map_or(none, |x| x[i])]).collect() };
        // Bumps are stored blue first by the tool: blue = roughness... read as red, green, blue = x, y, roughness.
        let out = [mix(&a, &h, 128), mix(&b, &m, 0)];
        Ok(out.map(|p| resize(p, t.size, size)))
    }
}

/// Halves until it is close, then blends.
fn resize(mut p: Vec<u8>, mut from: usize, to: usize) -> Vec<u8> {
    while from >= to * 2 {
        p = half(&p, from);
        from /= 2;
    }
    if from == to {
        return p;
    }
    let mut out = vec![0u8; to * to * 4];
    let k = from as f32 / to as f32;
    for y in 0..to {
        let fy = ((y as f32 + 0.5) * k - 0.5).max(0.0);
        let (y0, wy) = (fy as usize, fy.fract());
        let y1 = (y0 + 1).min(from - 1);
        for x in 0..to {
            let fx = ((x as f32 + 0.5) * k - 0.5).max(0.0);
            let (x0, wx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(from - 1);
            for c in 0..4 {
                let g = |x: usize, y: usize| p[(y * from + x) * 4 + c] as f32;
                let v = (g(x0, y0) * (1.0 - wx) + g(x1, y0) * wx) * (1.0 - wy) + (g(x0, y1) * (1.0 - wx) + g(x1, y1) * wx) * wy;
                out[(y * to + x) * 4 + c] = (v + 0.5) as u8;
            }
        }
    }
    out
}

pub fn half(p: &[u8], size: usize) -> Vec<u8> {
    let n = (size / 2).max(1);
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            for c in 0..4 {
                let g = |dx: usize, dy: usize| p[((y * 2 + dy) * size + x * 2 + dx) * 4 + c] as u32;
                out.push(((g(0, 0) + g(1, 0) + g(0, 1) + g(1, 1) + 2) / 4) as u8);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_pack_gives_a_message_and_no_crash() {
        assert!(Pack::read(vec![]).is_err());
        assert!(Pack::read(b"CITY\xff\xff\xff\xff{}".to_vec()).is_err());
        let head = br#"{"materials":[],"textures":[],"meshes":[{"name":"a","nv":9999999,"ni":3,"v":0,"i":0}],"sky":{"size":[1,1],"sun":[0,0],"at":0}}"#;
        let mut d = b"CITY".to_vec();
        d.extend((head.len() as u32).to_le_bytes());
        d.extend(head);
        assert!(Pack::read(d).is_err());
    }

    #[test]
    fn pictures_keep_their_colour_when_resized() {
        let p = [10u8, 20, 30, 40].repeat(16);
        assert_eq!(resize(p.clone(), 4, 2), [10, 20, 30, 40].repeat(4));
        assert_eq!(resize(p, 4, 6), [10, 20, 30, 40].repeat(36));
    }
}
