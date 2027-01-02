//! Says why a game stuttered. Compares the moments with slow frames to the calm moments of the same measurement.
//!
//! Only what was measured counts. When nothing stands out, it says so.

use serde::{Deserialize, Serialize};

/// How the PC was doing, about once a second.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    /// When it was read, in steps of 100 ns on the same clock as the frames.
    #[serde(skip)]
    pub clock: i64,
    /// Seconds since the first frame.
    pub at: f64,
    /// Load of the whole processor, in percent.
    pub cpu: f32,
    /// Load of the busiest processor thread, in percent.
    pub thread: f32,
    pub cpu_mhz: Option<u32>,
    pub cpu_c: Option<f32>,
    pub gpu: Option<f32>,
    pub gpu_mhz: Option<u32>,
    pub gpu_c: Option<f32>,
    pub gpu_hot_c: Option<f32>,
    /// Share of the graphics card's memory in use, 0 to 1.
    pub vram: Option<f32>,
    /// Share of the PC's memory that is free, 0 to 1.
    pub free: f32,
    /// The other program that used the processor most, and its share of the whole processor in percent.
    pub other: Option<(String, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hitch {
    pub at: f64,
    pub ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cause {
    pub id: String,
    pub title: String,
    /// What was seen.
    pub seen: String,
    /// What to do about it.
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// Ordinary time between two frames.
    pub usual_ms: f64,
    pub hitches: Vec<Hitch>,
    pub per_minute: f64,
    /// "smooth", "some" or "many".
    pub level: String,
    pub causes: Vec<Cause>,
    /// What holds the frame rate back most of the time: "gpu", "cpu" or "unknown".
    pub limit: String,
    pub moments: Vec<Moment>,
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_unstable_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Frames that took far longer than the ones around them. Times in steps of 100 ns, sorted.
pub fn hitches(t: &[i64]) -> Vec<Hitch> {
    const AROUND: usize = 30;
    let gaps: Vec<f64> = t.windows(2).map(|w| (w[1] - w[0]) as f64 / 10_000.0).collect();
    let mut out: Vec<Hitch> = Vec::new();
    for (i, &ms) in gaps.iter().enumerate() {
        // Cheap test first: nobody sees a single frame that is under 8 ms late. Two seconds without a picture is a loading screen or a switch to the desktop.
        if !(8.0..2000.0).contains(&ms) {
            continue;
        }
        let mut near: Vec<f64> = gaps[i.saturating_sub(AROUND)..(i + AROUND + 1).min(gaps.len())].to_vec();
        let usual = median(&mut near);
        if ms < usual * 2.5 || ms - usual < 8.0 {
            continue;
        }
        let at = (t[i + 1] - t[0]) as f64 / 1e7;
        // One hitch is often several slow frames in a row.
        match out.last_mut().filter(|h| at - h.at < 0.25) {
            Some(h) => h.ms = h.ms.max(ms),
            None => out.push(Hitch { at, ms }),
        }
    }
    out
}

/// The reading that covers a point in time. Each one tells about the time since the one before.
fn moment_of(moments: &[Moment], at: f64) -> Option<usize> {
    moments.iter().position(|m| m.at >= at - 0.1).filter(|&i| moments[i].at - at < 3.0)
}

fn share(part: usize, all: usize) -> f64 {
    if all == 0 { 0.0 } else { part as f64 / all as f64 }
}

fn cause(id: &str, title: impl Into<String>, seen: impl Into<String>, tip: &str) -> Cause {
    Cause { id: id.into(), title: title.into(), seen: seen.into(), tip: tip.into() }
}

/// `t` are the game's frames, `moments` what the PC did meanwhile.
pub fn explain(t: &[i64], mut moments: Vec<Moment>) -> Report {
    let mut t = t.to_vec();
    t.sort_unstable();
    let (Some(&first), Some(&last)) = (t.first(), t.last()) else { return Report::default() };
    for m in &mut moments {
        m.at = (m.clock - first) as f64 / 1e7;
    }
    let length = (last - first) as f64 / 1e7;
    // Before the game drew and after it stopped is not about the game.
    moments.retain(|m| m.at > 0.0 && m.at < length + 1.5);
    let mut gaps: Vec<f64> = t.windows(2).map(|w| (w[1] - w[0]) as f64 / 10_000.0).collect();
    let usual_ms = median(&mut gaps);
    let all = hitches(&t);
    let per_minute = if length > 0.0 { all.len() as f64 / length * 60.0 } else { 0.0 };
    let level = if per_minute < 2.0 { "smooth" } else if per_minute < 10.0 { "some" } else { "many" };
    let limit = limit(&moments);
    let mut causes = if all.is_empty() { Vec::new() } else { causes(&all, &moments, length) };
    if causes.is_empty() && level != "smooth" {
        causes.push(cause("none", "Nothing on this PC stands out", "Processor, graphics card, memory and temperature looked the same in the slow moments as in the calm ones.", "It can be the game itself, its server, or a driver. Run the delay test on the Drivers page next, and measure once more in another map."));
    }
    let mut shown = all;
    if shown.len() > 300 {
        shown.sort_by(|a, b| b.ms.total_cmp(&a.ms));
        shown.truncate(300);
        shown.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    Report { usual_ms, hitches: shown, per_minute, level: level.into(), causes, limit: limit.into(), moments }
}

fn limit(moments: &[Moment]) -> &'static str {
    let mut gpu: Vec<f64> = moments.iter().filter_map(|m| m.gpu.map(f64::from)).collect();
    if gpu.len() < 3 {
        return "unknown";
    }
    match median(&mut gpu) {
        g if g >= 93.0 => "gpu",
        g if g < 85.0 => "cpu",
        _ => "unknown",
    }
}

fn causes(all: &[Hitch], moments: &[Moment], length: f64) -> Vec<Cause> {
    let hit: Vec<usize> = all.iter().filter_map(|h| moment_of(moments, h.at)).collect();
    let slow: std::collections::BTreeSet<usize> = hit.iter().copied().collect();
    let calm: Vec<&Moment> = moments.iter().enumerate().filter(|(i, _)| !slow.contains(i)).map(|(_, m)| m).collect();
    // How often something was true in the slow moments and in the calm ones.
    let often = |f: &dyn Fn(&Moment) -> bool| (share(hit.iter().filter(|&&i| f(&moments[i])).count(), hit.len()), share(calm.iter().filter(|m| f(m)).count(), calm.len()));
    let percent = |v: f64| format!("{:.0}%", v * 100.0);
    let top = |f: &dyn Fn(&Moment) -> Option<u32>| moments.iter().filter_map(f).max().unwrap_or(0) as f32;
    let (cpu_top, gpu_top) = (top(&|m| m.cpu_mhz), top(&|m| m.gpu_mhz));
    let warmest = |f: &dyn Fn(&Moment) -> Option<f32>| hit.iter().filter_map(|&i| f(&moments[i])).fold(0.0f32, f32::max);
    let mut out = Vec::new();

    let (in_slow, _) = often(&|m| m.vram.is_some_and(|v| v >= 0.97));
    if in_slow >= 0.5 {
        out.push(cause("vram", "The graphics card's memory was full", format!("Over 97% of it was in use in {} of the slow moments.", percent(in_slow)), "Lower the texture quality one step in the game, and close browsers and launchers before you play."));
    }
    let (in_slow, _) = often(&|m| m.free < 0.07);
    if in_slow >= 0.5 {
        out.push(cause("memory", "The PC's memory was full", format!("Less than 7% was free in {} of the slow moments, so Windows had to use the disk.", percent(in_slow)), "Close programs you do not need. Free memory on Home helps for a moment, more memory helps for good."));
    }
    // Hot alone is no problem. Hot and slower than before is.
    let (in_slow, _) = often(&|m| m.cpu_c.is_some_and(|c| c >= 89.0) && m.cpu_mhz.is_some_and(|f| (f as f32) < cpu_top * 0.92));
    if in_slow >= 0.4 {
        out.push(cause("cpu-heat", "The processor got too hot and slowed down", format!("Up to {:.0} degrees, with a lower clock in {} of the slow moments.", warmest(&|m| m.cpu_c), percent(in_slow)), "Clean the cooler and its fans from dust, check that the pump or the fan runs, and raise the fan curve in the BIOS."));
    }
    let (in_slow, _) = often(&|m| (m.gpu_c.is_some_and(|c| c >= 83.0) || m.gpu_hot_c.is_some_and(|c| c >= 105.0)) && m.gpu_mhz.is_some_and(|f| (f as f32) < gpu_top * 0.92));
    if in_slow >= 0.4 {
        out.push(cause("gpu-heat", "The graphics card got too hot and slowed down", format!("Up to {:.0} degrees, with a lower clock in {} of the slow moments.", warmest(&|m| m.gpu_c), percent(in_slow)), "Clean its fans from dust and let more air into the case. An FPS limit in the game also cools it."));
    }
    if let Some(c) = background(&hit, moments, &calm) {
        out.push(c);
    }
    let (in_slow, in_calm) = often(&|m| m.cpu >= 92.0);
    if in_slow >= 0.5 && (in_slow >= in_calm + 0.25 || in_calm >= 0.5) {
        out.push(cause("cpu", "The processor had nothing left", format!("All of it was busy in {} of the slow moments.", percent(in_slow)), "Set an FPS limit a little below your average, lower view distance, effects and shadows, and start Game Mode before you play."));
    }
    let (in_slow, in_calm) = often(&|m| m.gpu.is_some_and(|g| g >= 97.0));
    if in_slow >= 0.7 && in_slow >= in_calm + 0.25 {
        out.push(cause("gpu", "The graphics card had nothing left", format!("It was at its limit in {} of the slow moments.", percent(in_slow)), "Lower the resolution or the render scale, or set an FPS limit a little below your average."));
    }
    if let Some(c) = rhythm(all) {
        out.push(c);
    }
    let early = all.iter().filter(|h| h.at < length / 3.0).count();
    if length >= 45.0 && all.len() >= 5 && share(early, all.len()) >= 0.7 && !out.iter().any(|c| matches!(c.id.as_str(), "vram" | "memory")) {
        out.push(cause("loading", "Probably the game preparing its graphics", format!("{early} of {} came in the first third, and then it got calmer.", all.len()), "Games build shaders the first time something is shown, also after a driver update. Play one more match and measure again. Do not clear the shader cache."));
    }
    out
}

/// Another program that worked in the slow moments and rested in the calm ones.
fn background(hit: &[usize], moments: &[Moment], calm: &[&Moment]) -> Option<Cause> {
    const MUCH: f32 = 6.0;
    let mut names = std::collections::BTreeMap::<&str, (usize, f32)>::new();
    for &i in hit {
        if let Some((n, load)) = moments[i].other.as_ref().filter(|o| o.1 >= MUCH) {
            let e = names.entry(n).or_default();
            e.0 += 1;
            e.1 = e.1.max(*load);
        }
    }
    let (name, (n, most)) = names.into_iter().max_by_key(|(_, v)| v.0)?;
    let in_calm = share(calm.iter().filter(|m| m.other.as_ref().is_some_and(|o| o.0 == name && o.1 >= MUCH)).count(), calm.len());
    let in_slow = share(n, hit.len());
    (n >= 2 && in_slow >= 0.4 && in_slow >= in_calm + 0.25).then(|| {
        cause("background", format!("{name} was working at the same time"), format!("It took up to {most:.0}% of the whole processor in {:.0}% of the slow moments, and much less in between.", in_slow * 100.0), "Close it while you play. The Games page shows what takes power right now.")
    })
}

/// Stutter with the same time in between comes from something that wakes up on a timer. Other hitches may come in between,
/// as they do in every game, so it looks for a beat that most of them follow and that is hardly ever missed.
fn rhythm(all: &[Hitch]) -> Option<Cause> {
    let mut long = all.to_vec();
    long.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    long.truncate(all.len().div_ceil(2));
    long.sort_by(|a, b| a.at.total_cmp(&b.at));
    // The longest ones are felt the most, and what causes them can drown among small ones.
    let (hit, of, beat, which) = beat(all).map(|(h, b)| (h, all.len(), b, "")).or_else(|| beat(&long).map(|(h, b)| (h, long.len(), b, "longest ")))?;
    Some(cause("rhythm", format!("Something happens every {beat:.1} seconds"), format!("{hit} of the {of} {which}hitches follow the same beat."), "Programs for lights, fans and monitoring often do this. Close them one at a time and measure again."))
}

/// How many hitches follow a beat, and its length in seconds.
fn beat(all: &[Hitch]) -> Option<(usize, f64)> {
    const MOST: usize = 150;
    if !(6..=MOST).contains(&all.len()) {
        return None;
    }
    let last = all[all.len() - 1].at;
    let mut best: Option<(usize, usize, f64)> = None;
    for (i, from) in all.iter().enumerate().take(all.len() / 2) {
        for to in &all[i + 1..] {
            // The further apart the two are, the better they tell the time of one beat.
            for beats in 4..=60 {
                let beat = (to.at - from.at) / beats as f64;
                if beat > 30.0 {
                    continue;
                }
                if beat < 1.0 {
                    break;
                }
                let near = (beat * 0.06).min(0.2);
                let mut hit = std::collections::BTreeSet::new();
                for h in &all[i..] {
                    let n = ((h.at - from.at) / beat).round();
                    if (h.at - from.at - n * beat).abs() <= near {
                        hit.insert(n as usize);
                    }
                }
                let should = ((last - from.at) / beat).floor() as usize + 1;
                if hit.len() >= 6 && share(hit.len(), should) >= 0.8 && share(hit.len(), all.len()) >= 0.6 && best.is_none_or(|b| hit.len() > b.0) {
                    best = Some((hit.len(), should, beat));
                }
            }
        }
    }
    best.map(|(hit, _, beat)| (hit, beat))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5 ms per frame for some seconds, with a slow frame at the given times.
    fn frames(seconds: f64, slow: &[f64], ms: i64) -> Vec<i64> {
        let (mut t, mut left) = (vec![0i64], slow.to_vec());
        while (*t.last().unwrap() as f64) < seconds * 1e7 {
            let now = *t.last().unwrap();
            let hit = left.first().is_some_and(|s| now as f64 >= s * 1e7);
            if hit {
                left.remove(0);
            }
            t.push(now + if hit { ms * 10_000 } else { 50_000 });
        }
        t
    }
    fn moments(seconds: usize, f: impl Fn(usize, &mut Moment)) -> Vec<Moment> {
        (1..=seconds).map(|s| {
            let mut m = Moment { clock: s as i64 * 10_000_000, cpu: 40.0, thread: 70.0, cpu_mhz: Some(5000), cpu_c: Some(65.0), gpu: Some(60.0), gpu_mhz: Some(2600), gpu_c: Some(60.0), vram: Some(0.5), free: 0.5, other: Some(("discord.exe".into(), 1.0)), ..Default::default() };
            f(s, &mut m);
            m
        }).collect()
    }
    const SLOW: [f64; 6] = [5.5, 11.5, 13.5, 24.5, 37.5, 55.5];
    fn ids(r: &Report) -> Vec<&str> {
        r.causes.iter().map(|c| c.id.as_str()).collect()
    }
    /// The reading that covers a slow frame.
    fn is_slow(s: usize) -> bool {
        SLOW.iter().any(|x| x.ceil() as usize == s)
    }

    #[test]
    fn only_frames_that_stand_out_are_jerks() {
        assert!(hitches(&frames(20.0, &[], 0)).is_empty());
        assert_eq!(hitches(&frames(20.0, &[5.0, 12.0], 60)).len(), 2);
        assert!(hitches(&frames(20.0, &[5.0], 10)).is_empty(), "5 ms late is not seen");
        assert!(hitches(&frames(20.0, &[5.0], 4000)).is_empty(), "a loading screen is not a hitch");
        assert_eq!(hitches(&frames(20.0, &[5.0, 5.05, 5.1], 30)).len(), 1, "slow frames in a row are one hitch");
        // A steady 30 FPS is slow but not uneven.
        assert!(hitches(&(0..600).map(|i| i * 333_333).collect::<Vec<_>>()).is_empty());
        assert!(hitches(&[]).is_empty() && hitches(&[1]).is_empty());
    }

    #[test]
    fn a_smooth_game_gets_no_blame() {
        let r = explain(&frames(60.0, &[], 0), moments(60, |_, m| m.cpu = 100.0));
        assert_eq!((r.level.as_str(), r.causes.len(), r.limit.as_str()), ("smooth", 0, "cpu"));
        assert!((r.usual_ms - 5.0).abs() < 1e-9);
        assert_eq!(explain(&[], vec![]), Report::default());
    }

    #[test]
    fn each_cause_is_found_alone() {
        let t = frames(60.0, &SLOW, 60);
        let with = |f: &dyn Fn(&mut Moment)| explain(&t, moments(60, |s, m| if is_slow(s) { f(m) }));
        assert_eq!(ids(&with(&|m| m.vram = Some(0.99))), ["vram"]);
        assert_eq!(ids(&with(&|m| m.free = 0.03)), ["memory"]);
        assert_eq!(ids(&with(&|m| { m.cpu_c = Some(100.0); m.cpu_mhz = Some(3900) })), ["cpu-heat"]);
        assert_eq!(ids(&with(&|m| { m.gpu_c = Some(87.0); m.gpu_mhz = Some(1900) })), ["gpu-heat"]);
        assert_eq!(ids(&with(&|m| m.cpu = 99.0)), ["cpu"]);
        assert_eq!(ids(&with(&|m| m.gpu = Some(99.0))), ["gpu"]);
        let r = with(&|m| m.other = Some(("backup.exe".into(), 30.0)));
        assert_eq!(ids(&r), ["background"]);
        assert!(r.causes[0].title.contains("backup.exe"));
        assert_eq!(r.level, "some");
    }

    #[test]
    fn hot_without_slowing_down_is_not_blamed() {
        // A Ryzen is made to run at 95 degrees.
        let r = explain(&frames(60.0, &SLOW, 60), moments(60, |_, m| m.cpu_c = Some(95.0)));
        assert_eq!(ids(&r), ["none"]);
    }

    #[test]
    fn a_program_that_always_works_is_not_blamed() {
        let r = explain(&frames(60.0, &SLOW, 60), moments(60, |_, m| m.other = Some(("obs64.exe".into(), 12.0))));
        assert_eq!(ids(&r), ["none"]);
    }

    #[test]
    fn a_timer_and_shaders_are_recognised() {
        let even: Vec<f64> = (1..=11).map(|i| i as f64 * 5.0).collect();
        let r = explain(&frames(60.0, &even, 60), moments(60, |_, _| ()));
        assert_eq!(ids(&r), ["rhythm"]);
        assert!(r.causes[0].title.contains("5.0 seconds"), "{}", r.causes[0].title);
        let r = explain(&frames(60.0, &[1.5, 2.2, 4.9, 6.0, 9.9, 13.0, 18.5, 41.0], 60), moments(60, |_, _| ()));
        assert_eq!(ids(&r), ["loading"]);
    }

    #[test]
    fn a_beat_is_found_among_other_hitches_but_never_made_up() {
        let h = |t: &[f64]| { let mut t = t.to_vec(); t.sort_by(f64::total_cmp); t.into_iter().map(|at| Hitch { at, ms: 60.0 }).collect::<Vec<_>>() };
        // What CI saw: every third second, and a few of its own in between.
        let mut real: Vec<f64> = (1..=10).map(|i| i as f64 * 3.0 + (i % 3) as f64 * 0.03).collect();
        real.extend([0.7, 10.4]);
        assert!(rhythm(&h(&real)).unwrap().title.contains("3.0 seconds"));
        real.extend([13.2, 19.9, 25.1]);
        assert!(rhythm(&h(&real)).unwrap().title.contains("3.0 seconds"));
        // One missed beat is fine.
        assert!(rhythm(&h(&[5.0, 10.0, 15.0, 25.0, 30.0, 35.0, 40.0])).unwrap().title.contains("5.0 seconds"));
        // Half of them are small ones from something else.
        let mut mixed = h(&(1..=10).map(|i| i as f64 * 3.0).collect::<Vec<_>>());
        mixed.extend([0.4, 1.3, 4.4, 5.2, 7.7, 10.6, 13.5, 14.1, 17.3, 20.2, 22.6, 25.8, 28.5].map(|at| Hitch { at, ms: 41.0 }));
        mixed.iter_mut().filter(|h| h.ms > 50.0).for_each(|h| h.ms = 120.0);
        mixed.sort_by(|a, b| a.at.total_cmp(&b.at));
        let c = rhythm(&mixed).unwrap();
        assert!(c.title.contains("3.0 seconds") && c.seen.contains("longest"), "{c:?}");
        // Thousands of games with hitches at random.
        let (mut seed, mut wrong) = (1u64, 0);
        for round in 0..3000 {
            let t: Vec<f64> = (0..6 + round % 40).map(|_| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % 1_000_000) as f64 / 1_000_000.0 * 60.0 }).collect();
            let mut t = h(&t);
            t.iter_mut().for_each(|x| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; x.ms = 30.0 + (seed % 100) as f64 });
            wrong += usize::from(rhythm(&t).is_some());
        }
        assert!(wrong <= 15, "{wrong} of 3000 games got a beat they do not have");
        println!("{wrong} of 3000");
        // The worst case for the search must not keep anybody waiting.
        let clock = std::time::Instant::now();
        let many: Vec<f64> = (0..150).map(|i| (i * 7919 % 1000) as f64 * 0.6).collect();
        rhythm(&h(&many));
        println!("150 hitches took {:?}", clock.elapsed());
        assert!(rhythm(&h(&(0..150).map(|i| i as f64 * 0.41).collect::<Vec<_>>())).is_none());
    }

    #[test]
    fn without_readings_it_says_so_instead_of_guessing() {
        let r = explain(&frames(60.0, &SLOW, 60), vec![]);
        assert_eq!((ids(&r), r.limit.as_str()), (vec!["none"], "unknown"));
    }
}
