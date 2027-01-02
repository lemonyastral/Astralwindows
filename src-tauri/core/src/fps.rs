//! Measures the frame rate of games by listening to Windows' own event log for graphics (ETW), the way PresentMon does.
//! Nothing is loaded into the game and its memory is never read.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// When each frame was handed to Windows, in steps of 100 ns.
pub type Frames = HashMap<(u32, u64), Vec<i64>>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub frames: usize,
    pub seconds: f64,
    pub average: f64,
    /// Mean speed of the slowest 1% of the frames.
    pub low1: f64,
    pub low01: f64,
    pub worst_ms: f64,
    /// Average for each second, for the curve.
    pub curve: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub at: u64,
    pub game: String,
    pub stats: Stats,
    /// Why it stuttered. Older runs have none.
    #[serde(default)]
    pub report: Option<crate::stutter::Report>,
}

/// `None` when there are too few frames to say anything.
pub fn analyse(times: &[i64]) -> Option<Stats> {
    let mut t = times.to_vec();
    t.sort_unstable();
    let mut gaps: Vec<f64> = t.windows(2).map(|w| (w[1] - w[0]) as f64 / 10_000.0).collect();
    let total = gaps.iter().sum::<f64>() / 1000.0;
    if gaps.len() < 100 || total < 2.0 {
        return None;
    }
    let first = t[0];
    let mut curve = vec![0.0; total as usize];
    for x in &t[1..] {
        if let Some(c) = curve.get_mut(((x - first) / 10_000_000) as usize) {
            *c += 1.0;
        }
    }
    gaps.sort_unstable_by(|a, b| b.total_cmp(a));
    let slowest = |part: f64| {
        let n = ((gaps.len() as f64 * part).ceil() as usize).max(1);
        1000.0 / (gaps[..n].iter().sum::<f64>() / n as f64)
    };
    Some(Stats { frames: gaps.len(), seconds: total, average: gaps.len() as f64 / total, low1: slowest(0.01), low01: slowest(0.001), worst_ms: gaps[0], curve })
}

/// Windows' own programs and browsers also draw with DirectX.
const NOT_GAMES: &[&str] = &["dwm.exe", "explorer.exe", "msedgewebview2.exe", "astral-windows-tool.exe", "msedge.exe", "chrome.exe", "firefox.exe", "brave.exe", "opera.exe", "discord.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "searchhost.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe", "nvidia overlay.exe", "nvidia app.exe", "obs64.exe", "spotify.exe", "applicationframehost.exe", "textinputhost.exe", "lockapp.exe", "code.exe", "windowsterminal.exe"];

/// The program with the most frames that is not a part of Windows, a browser or a launcher, and its frames.
pub fn pick<'a>(frames: &'a Frames, name: &dyn Fn(u32) -> Option<String>) -> Option<(String, Stats, &'a [i64])> {
    let mut best: Option<(String, &Vec<i64>)> = None;
    for ((pid, _), t) in frames {
        if best.as_ref().is_some_and(|b| b.1.len() >= t.len()) {
            continue;
        }
        let Some(n) = name(*pid) else { continue };
        if !NOT_GAMES.contains(&n.to_lowercase().as_str()) {
            best = Some((n, t));
        }
    }
    best.and_then(|(n, t)| Some((n, analyse(t)?, t.as_slice())))
}

pub fn load(path: &Path) -> Vec<Run> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
/// Newest first.
pub fn save(path: &Path, run: Run) -> Result<Vec<Run>, String> {
    let mut all = load(path);
    // The readings of each second are only shown for the newest run, and would make the file grow to megabytes.
    all.iter_mut().filter_map(|r| r.report.as_mut()).for_each(|r| r.moments.clear());
    all.insert(0, run);
    all.truncate(40);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, serde_json::to_string(&all).map_err(|e| e.to_string())?).map_err(|e| format!("Could not save the result: {e}"))?;
    Ok(all)
}

#[cfg(windows)]
mod etw {
    use super::Frames;
    use std::ffi::c_void;
    use std::sync::Mutex;
    use windows_sys::core::GUID;
    use windows_sys::Win32::System::Diagnostics::Etw::*;

    const DXGI: GUID = GUID::from_u128(0xCA11C036_0102_4A2D_A6AD_F03CFED5D3C9);
    const D3D9: GUID = GUID::from_u128(0x783ACA0A_790E_4D7F_8451_AA850511C6B9);
    const NAME: &str = "AstralFrameRate";

    /// Room for the settings and the name behind them.
    #[repr(C)]
    struct Session {
        p: EVENT_TRACE_PROPERTIES,
        name: [u16; 64],
    }
    fn session() -> Session {
        // SAFETY: plain numbers and handles, for which zero is a valid value.
        let mut s: Session = unsafe { std::mem::zeroed() };
        s.p.Wnode.BufferSize = std::mem::size_of::<Session>() as u32;
        s.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        s.p.Wnode.ClientContext = 1; // the precise clock
        s.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        s.p.BufferSize = 64;
        s.p.MinimumBuffers = 32;
        s.p.MaximumBuffers = 128;
        s.p.FlushTimer = 1;
        s.p.LoggerNameOffset = std::mem::offset_of!(Session, name) as u32;
        s
    }

    unsafe extern "system" fn on_event(e: *mut EVENT_RECORD) {
        // SAFETY: Windows gives a valid record that lives during this call.
        let e = unsafe { &*e };
        let id = e.EventHeader.EventDescriptor.Id;
        let same = |g: &GUID| e.EventHeader.ProviderId.data1 == g.data1;
        // The start of Present and PresentMultiplaneOverlay in DXGI, and of Present in Direct3D 9.
        let dxgi = same(&DXGI) && (id == 42 || id == 55);
        if !dxgi && !(same(&D3D9) && id == 1) {
            return;
        }
        let data = if e.UserData.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(e.UserData as *const u8, e.UserDataLength as usize) } };
        // First which picture chain, then the flags. A test call (flag 1) shows nothing.
        let chain = data.get(..8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
        if dxgi && data.get(8..12).is_some_and(|b| b[0] & 1 == 1) {
            return;
        }
        // SAFETY: the context is the Mutex that `measure` keeps alive until ProcessTrace has returned.
        let frames = unsafe { &*(e.UserContext as *const Mutex<Frames>) };
        if let Ok(mut f) = frames.lock() {
            f.entry((e.EventHeader.ProcessId, chain)).or_default().push(e.EventHeader.TimeStamp);
        }
    }

    /// Listens while `go_on` says so.
    pub fn measure(mut go_on: impl FnMut() -> bool) -> Result<Frames, String> {
        let name: Vec<u16> = NAME.encode_utf16().chain([0]).collect();
        let frames: Mutex<Frames> = Mutex::new(Frames::new());
        let mut handle = CONTROLTRACE_HANDLE::default();
        // SAFETY: every pointer is to a local that outlives the call, and Session has room for the name.
        unsafe {
            // Left over if Astral was closed in the middle of a measurement.
            let mut old = session();
            ControlTraceW(CONTROLTRACE_HANDLE::default(), name.as_ptr(), &mut old.p, EVENT_TRACE_CONTROL_STOP);
            let mut s = session();
            let r = StartTraceW(&mut handle, name.as_ptr(), &mut s.p);
            if r != 0 {
                return Err(format!("Windows did not start the measurement (code {r})."));
            }
            let stop = || {
                let mut end = session();
                ControlTraceW(handle, std::ptr::null(), &mut end.p, EVENT_TRACE_CONTROL_STOP);
            };
            for g in [&DXGI, &D3D9] {
                let r = EnableTraceEx2(handle, g, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_INFORMATION as u8, 0, 0, 0, std::ptr::null());
                if r != 0 {
                    stop();
                    return Err(format!("Windows did not start the measurement (code {r})."));
                }
            }
            let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
            log.LoggerName = name.as_ptr() as *mut u16;
            log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            log.Anonymous2.EventRecordCallback = Some(on_event);
            log.Context = &frames as *const Mutex<Frames> as *mut c_void;
            let trace = OpenTraceW(&mut log);
            if trace.Value == u64::MAX {
                stop();
                return Err("Windows did not open the measurement.".into());
            }
            std::thread::scope(|sc| {
                sc.spawn(move || ProcessTrace(&trace, 1, std::ptr::null(), std::ptr::null()));
                while go_on() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                stop();
                CloseTrace(trace);
            });
        }
        frames.into_inner().map_err(|_| "The measurement failed.".into())
    }
}
#[cfg(windows)]
pub use etw::measure;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_frames_show_in_the_lows() {
        // 990 frames of 5 ms and 10 of 25 ms.
        let mut t = vec![0i64];
        for i in 0..1000 {
            t.push(t[i] + if i % 100 == 99 { 250_000 } else { 50_000 });
        }
        let s = analyse(&t).unwrap();
        assert_eq!(s.frames, 1000);
        assert!((s.seconds - 5.2).abs() < 1e-9 && (s.average - 1000.0 / 5.2).abs() < 1e-6);
        assert!((s.low1 - 40.0).abs() < 1e-6 && (s.low01 - 40.0).abs() < 1e-6 && (s.worst_ms - 25.0).abs() < 1e-9);
        assert_eq!(s.curve.len(), 5);
        t.reverse();
        assert_eq!(analyse(&t).unwrap(), s, "the order of the events does not matter");
        assert!(analyse(&t[..50]).is_none() && analyse(&[]).is_none());
    }

    #[test]
    fn the_game_is_picked_not_windows() {
        let frames = |ms: i64, n: i64| (0..n).map(|i| i * ms * 10_000).collect::<Vec<_>>();
        let f: Frames = [((1, 0), frames(1, 9000)), ((2, 0), frames(4, 2000)), ((2, 7), frames(100, 60)), ((3, 0), frames(16, 500)), ((4, 0), frames(1, 9999))].into();
        let name = |p: u32| match p { 1 => Some("dwm.exe".to_string()), 2 => Some("cs2.exe".into()), 3 => Some("other.exe".into()), _ => None };
        let (g, s, t) = pick(&f, &name).unwrap();
        assert_eq!(t.len(), 2000);
        assert_eq!(g, "cs2.exe");
        assert!((s.average - 250.0).abs() < 0.01);
        assert!(pick(&Frames::new(), &name).is_none());
    }
}
