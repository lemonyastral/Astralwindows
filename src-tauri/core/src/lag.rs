//! Measures how much the ping grows while the connection is full ("bufferbloat"). That is what is felt when somebody
//! else at home downloads something.

use serde::Serialize;
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Cloudflare's name server, close to almost everybody.
const FAR: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);
/// Files and answers made for measuring a line. The next one is used when the one before says no.
const DOWN: &[&str] = &["https://speed.cloudflare.com/__down?bytes=25000000", "https://hel1-speed.hetzner.com/100MB.bin", "https://fsn1-speed.hetzner.com/100MB.bin", "https://proof.ovh.net/files/100Mb.dat"];
const UP: &str = "https://speed.cloudflare.com/__up";
/// What the window looks for: an upload that could not be measured does not spoil the rest.
pub const NO_SERVER: &str = "The server for this part did not answer. Try again in a few minutes.";
const AT_ONCE: usize = 6;
/// A fast line fills itself long before this. Stops the test from eating somebody's whole month.
const MOST_BYTES: u64 = 700_000_000;
/// Fewer pings than this say nothing.
const FEWEST: usize = 15;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Pings {
    /// Half of them were faster than this.
    pub usual_ms: f64,
    /// One in twenty was slower than this.
    pub worst_ms: f64,
    /// Mean difference from one to the next.
    pub jitter_ms: f64,
    pub sent: u32,
    pub lost: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stage {
    pub internet: Pings,
    /// The router at home. `None` when it does not answer or cannot be found.
    pub router: Option<Pings>,
    /// Speed while the line was full.
    pub mbps: Option<f64>,
}

/// `None` is a ping that never came back.
pub fn sum_up(all: &[Option<f64>]) -> Option<Pings> {
    let back: Vec<f64> = all.iter().flatten().copied().collect();
    if back.is_empty() {
        return None;
    }
    let mut s = back.clone();
    s.sort_unstable_by(f64::total_cmp);
    let at = |p: f64| s[((s.len() - 1) as f64 * p).round() as usize];
    let jitter = back.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (back.len() - 1).max(1) as f64;
    Some(Pings { usual_ms: at(0.5), worst_ms: at(0.95), jitter_ms: jitter, sent: all.len() as u32, lost: (all.len() - back.len()) as u32 })
}

/// Asks to open a connection. Also a "no" is an answer, and takes just as long.
pub fn knock(to: Ipv4Addr, port: u16, wait: Duration) -> Option<f64> {
    let t = Instant::now();
    match TcpStream::connect_timeout(&SocketAddr::from((to, port)), wait) {
        Ok(_) => Some(t.elapsed().as_secs_f64() * 1000.0),
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => Some(t.elapsed().as_secs_f64() * 1000.0),
        Err(_) => None,
    }
}

#[cfg(windows)]
mod real {
    use super::*;
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestRoute, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, MIB_IPFORWARDROW};

    /// An ordinary ping, in milliseconds.
    pub fn ping(to: Ipv4Addr, wait_ms: u32) -> Option<f64> {
        let data = [0x41u8; 32];
        // Room for the answer, the data and an error, aligned for the structure.
        let mut answer = [0u64; 32];
        // SAFETY: the buffers outlive the call, which waits for the answer. The handle is closed once.
        unsafe {
            let h = IcmpCreateFile();
            if h == INVALID_HANDLE_VALUE {
                return None;
            }
            let t = Instant::now();
            let n = IcmpSendEcho(h, u32::from_le_bytes(to.octets()), data.as_ptr().cast(), data.len() as u16, std::ptr::null(), answer.as_mut_ptr().cast(), 256, wait_ms);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            IcmpCloseHandle(h);
            // The address is first, then the status. 0 is a real answer.
            (n > 0 && (answer[0] >> 32) == 0).then_some(ms)
        }
    }

    /// The router that the way to the internet goes through.
    pub fn router() -> Option<Ipv4Addr> {
        // SAFETY: plain numbers, for which zero is a valid value, and a pointer to a local.
        unsafe {
            let mut row: MIB_IPFORWARDROW = std::mem::zeroed();
            if GetBestRoute(u32::from_le_bytes(FAR.octets()), 0, &mut row) != 0 {
                return None;
            }
            Some(Ipv4Addr::from(row.dwForwardNextHop.to_le_bytes())).filter(|a| a.is_private() || a.is_link_local() || a.octets()[0] == 100)
        }
    }
}
#[cfg(windows)]
pub use real::{ping, router};
#[cfg(not(windows))]
pub fn ping(_: Ipv4Addr, _: u32) -> Option<f64> {
    None
}
#[cfg(not(windows))]
pub fn router() -> Option<Ipv4Addr> {
    None
}

/// A way to reach something that it answers on.
enum Way {
    Ping,
    Knock(u16),
}
fn way_to(to: Ipv4Addr, ports: &[u16]) -> Option<Way> {
    if (0..3).any(|_| ping(to, 1000).is_some()) {
        return Some(Way::Ping);
    }
    ports.iter().find(|p| knock(to, **p, Duration::from_millis(700)).is_some()).map(|p| Way::Knock(*p))
}
fn ask(to: Ipv4Addr, way: &Way) -> Option<f64> {
    match way {
        Way::Ping => ping(to, 1500),
        Way::Knock(port) => knock(to, *port, Duration::from_millis(1500)),
    }
}

fn agent(most: u64) -> ureq::Agent {
    ureq::Agent::config_builder().https_only(true).timeout_connect(Some(Duration::from_secs(5))).timeout_recv_response(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(most))).user_agent("Astral-Windows-Tool").build().into()
}

/// The first address that gives something, and why the others did not.
pub fn source(go_on: &dyn Fn() -> bool) -> Result<&'static str, String> {
    let agent = agent(10);
    let mut why = Vec::new();
    for u in DOWN.iter().take_while(|_| go_on()) {
        let mut b = [0u8; 4096];
        match agent.get(*u).call().map_err(|e| e.to_string()).and_then(|r| r.into_body().into_reader().read(&mut b).map_err(|e| e.to_string())) {
            Ok(n) if n > 0 => return Ok(u),
            Ok(_) => why.push("nothing came".to_string()),
            Err(e) => why.push(e),
        }
    }
    Err(format!("No server could fill the line ({}). Try again in a few minutes.", why.join(", ")))
}

/// Downloads nothing but noise until told to stop.
fn fill_down(from: &str, stop: &AtomicBool, bytes: &AtomicU64) {
    let agent = agent(40);
    let mut buf = vec![0u8; 64 * 1024];
    let mut misses = 0;
    while !stop.load(Ordering::Relaxed) && misses < 3 {
        let Ok(r) = agent.get(from).call() else {
            misses += 1;
            std::thread::sleep(Duration::from_millis(300));
            continue;
        };
        let mut from = r.into_body().into_reader();
        while !stop.load(Ordering::Relaxed) {
            match from.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => bytes.fetch_add(n as u64, Ordering::Relaxed),
            };
        }
    }
}

/// Zeros that are counted as they leave. Ends early when told to stop.
struct Zeros<'a> {
    left: u64,
    stop: &'a AtomicBool,
    bytes: &'a AtomicU64,
}
impl Read for Zeros<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return Ok(0);
        }
        let n = (buf.len() as u64).min(self.left) as usize;
        buf[..n].fill(0);
        self.left -= n as u64;
        self.bytes.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}
fn fill_up(_: &str, stop: &AtomicBool, bytes: &AtomicU64) {
    let agent = agent(40);
    let mut misses = 0;
    while !stop.load(Ordering::Relaxed) && misses < 3 {
        let mut body = Zeros { left: 10_000_000, stop, bytes };
        if agent.post(UP).send(ureq::SendBody::from_reader(&mut body)).is_err() {
            misses += 1;
        }
    }
}

/// One part of the test: "idle", "down" or "up". `go_on` can stop it early.
pub fn stage(which: &str, seconds: u32, go_on: &dyn Fn() -> bool) -> Result<Stage, String> {
    let fill: Option<fn(&str, &AtomicBool, &AtomicU64)> = match which {
        "idle" => None,
        "down" => Some(fill_down),
        "up" => Some(fill_up),
        _ => return Err("Unknown part of the test.".into()),
    };
    let far = way_to(FAR, &[443]).ok_or("The internet does not answer. Check the connection and try again.")?;
    let from = if which == "down" { source(go_on).map_err(|e| if go_on() { e } else { "Stopped.".into() })? } else { "" };
    let home = router().and_then(|r| Some((r, way_to(r, &[80, 443, 53])?)));
    let (stop, bytes) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
    let (mut internet, mut near) = (Vec::new(), Vec::new());
    let speed = {
        if let Some(f) = fill {
            for _ in 0..AT_ONCE {
                // Nobody waits for these: a server that has gone silent must not hold the answer back.
                let (stop, bytes) = (stop.clone(), bytes.clone());
                std::thread::spawn(move || f(from, &stop, &bytes));
            }
            // The line needs a moment to fill. A very fast one is quick about it.
            let filling = Instant::now();
            while filling.elapsed() < Duration::from_secs(2) && bytes.load(Ordering::Relaxed) < MOST_BYTES / 4 && go_on() {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        let (start, already) = (Instant::now(), bytes.load(Ordering::Relaxed));
        while start.elapsed() < Duration::from_secs(seconds as u64) && go_on() && (bytes.load(Ordering::Relaxed) < MOST_BYTES || internet.len() < FEWEST) {
            let t = Instant::now();
            internet.push(ask(FAR, &far));
            if let Some((r, way)) = &home {
                near.push(ask(*r, way));
            }
            std::thread::sleep(Duration::from_millis(if bytes.load(Ordering::Relaxed) > MOST_BYTES / 2 { 40 } else { 120 }).saturating_sub(t.elapsed()));
        }
        let moved = bytes.load(Ordering::Relaxed) - already;
        stop.store(true, Ordering::Relaxed);
        fill.map(|_| moved as f64 * 8.0 / 1e6 / start.elapsed().as_secs_f64().max(0.1))
    };
    if !go_on() {
        return Err("Stopped.".into());
    }
    if speed.is_some_and(|s| s < 0.05) {
        return Err(NO_SERVER.into());
    }
    let internet = sum_up(&internet).ok_or("The internet stopped answering in the middle of the test.")?;
    Ok(Stage { internet, router: sum_up(&near), mbps: speed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pings_are_summed_up_right() {
        let mut all: Vec<Option<f64>> = (1..=100).map(|i| Some(i as f64)).collect();
        all.push(None);
        let p = sum_up(&all).unwrap();
        assert_eq!((p.sent, p.lost), (101, 1));
        assert!((p.usual_ms - 51.0).abs() < 1.1 && (p.worst_ms - 95.0).abs() < 1.1 && (p.jitter_ms - 1.0).abs() < 1e-9);
        assert_eq!(sum_up(&[None, None]), None);
        assert_eq!(sum_up(&[]), None);
        assert_eq!(sum_up(&[Some(7.0)]).unwrap().jitter_ms, 0.0);
    }

    #[test]
    fn a_closed_door_also_answers() {
        // Nothing listens on a port that was just given back.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(knock(Ipv4Addr::LOCALHOST, port, Duration::from_secs(1)).is_some());
        assert!(stage("sideways", 1, &|| true).is_err());
    }

    /// Run by CI with [makers].
    #[test]
    #[ignore = "needs the internet"]
    fn the_servers_answer() {
        let agent = agent(20);
        for u in DOWN {
            let r = agent.get(*u).call().map(|r| (r.status().as_u16(), r.headers().get("content-length").cloned())).map_err(|e| e.to_string());
            println!("{u}: {r:?}");
        }
        for n in [1_000, 1_000_000, 10_000_000] {
            println!("up {n}: {:?}", agent.post(UP).send(&vec![0u8; n][..]).map(|r| r.status().as_u16()).map_err(|e| e.to_string()));
        }
        println!("chosen: {:?}", source(&|| true));
        for part in ["down", "up"] {
            println!("{part}: {:?}", stage(part, 4, &|| true));
        }
    }

    #[test]
    fn what_is_sent_stops_when_told() {
        let (stop, bytes) = (AtomicBool::new(false), AtomicU64::new(0));
        let mut z = Zeros { left: 10, stop: &stop, bytes: &bytes };
        let mut b = [1u8; 8];
        assert_eq!((z.read(&mut b).unwrap(), z.read(&mut b).unwrap(), z.read(&mut b).unwrap()), (8, 2, 0));
        assert_eq!(bytes.load(Ordering::Relaxed), 10);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(Zeros { left: 10, stop: &stop, bytes: &bytes }.read(&mut b).unwrap(), 0);
    }
}
