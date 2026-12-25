//! The memory test: how much the RAM can move per second, and how long one random read takes.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::hint::black_box;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub gb_per_second: f64,
    pub nanoseconds: f64,
}

/// Three big lists of numbers are read and written by all cores. Much bigger than any cache.
fn speed(mb: usize, seconds: f64) -> f64 {
    let n = mb * 1024 * 1024 / 8 / 3;
    let mut a = vec![1.0f64; n];
    let b: Vec<f64> = (0..n).into_par_iter().map(|i| i as f64).collect();
    let c = vec![3.0f64; n];
    let part = n.div_ceil(rayon::current_num_threads() * 4);
    let mut best = 0.0f64;
    let start = Instant::now();
    loop {
        let t = Instant::now();
        a.par_chunks_mut(part).zip(b.par_chunks(part)).zip(c.par_chunks(part)).for_each(|((a, b), c)| {
            for ((a, b), c) in a.iter_mut().zip(b).zip(c) {
                *a = b + 0.5 * c;
            }
        });
        black_box(&a);
        best = best.max((n * 24) as f64 / t.elapsed().as_secs_f64() / 1e9);
        if start.elapsed().as_secs_f64() > seconds {
            return best;
        }
    }
}

/// Every read tells where the next one is, so nothing can be guessed or done at the same time.
fn delay(mb: usize, reads: usize) -> f64 {
    let n = mb * 1024 * 1024 / 64;
    #[repr(align(64))]
    #[derive(Clone, Copy)]
    struct Line(u32);
    let mut next = vec![Line(0); n];
    let mut order: Vec<u32> = (0..n as u32).collect();
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    for i in (1..n).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        order.swap(i, (s % (i as u64 + 1)) as usize);
    }
    for i in 0..n {
        next[order[i] as usize] = Line(order[(i + 1) % n]);
    }
    let mut at = 0u32;
    let t = Instant::now();
    for _ in 0..reads {
        at = next[at as usize].0;
    }
    black_box(at);
    t.elapsed().as_secs_f64() * 1e9 / reads as f64
}

/// `free` is how many bytes of RAM are free. The test never takes more than a quarter of that.
pub fn run(free: u64, short: bool) -> Memory {
    let room = (free / 4 / (1024 * 1024)) as usize;
    let (big, time) = if short { (96, 0.3) } else { (768, 2.5) };
    Memory { gb_per_second: speed(big.min(room).max(48), time), nanoseconds: delay((big / 3).min(room).max(32), if short { 1_000_000 } else { 12_000_000 }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_believable_numbers() {
        let m = run(1 << 30, true);
        assert!((0.2..2000.0).contains(&m.gb_per_second), "{m:?}");
        assert!((0.5..2000.0).contains(&m.nanoseconds), "{m:?}");
    }
}
