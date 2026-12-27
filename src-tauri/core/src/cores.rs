//! Gives a game its own processor cores through Windows' CPU Sets.
//!
//! A CPU Set is a wish to the scheduler, not a lock. The only right asked for on the game is the one Windows
//! made for this (PROCESS_SET_LIMITED_INFORMATION). Its memory and files are never opened.

/// Where the tweak keeps its choice. Read by the app while it runs.
pub const KEY: &str = "Software\\Astral Windows Tool";
pub const VALUE: &str = "Cs2Cores";
/// Only the game this was measured in.
pub const GAME: &str = "cs2.exe";
pub const TWEAK: &str = "cs2-cores";

/// The other games are protected by anti-cheat that lets nobody open them. Windows hands a program's allowed
/// processors down to what it starts, so it is set on the launcher and the game is never touched.
pub const LAUNCHER_VALUE: &str = "LauncherCores";
pub const LAUNCHER_TWEAK: &str = "game-cores";
pub const LAUNCHERS: &[&str] = &["steam.exe", "EpicGamesLauncher.exe", "RiotClientServices.exe"];

/// One logical processor, as Windows describes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cpu {
    pub id: u32,
    pub group: u16,
    /// 0 is where Windows does most of its own work.
    pub index: u8,
    /// Two threads of one core share this.
    pub core: u8,
    pub cache: u8,
    /// Higher is faster.
    pub class: u8,
}

/// The processors the game should use. `mode` 1 leaves the first core to Windows, 2 also takes one thread per core.
pub fn choose(all: &[Cpu], mode: u32) -> Result<Vec<u32>, String> {
    let best = all.iter().map(|c| c.class).max().ok_or("Windows did not describe the processor.")?;
    let mut fast: Vec<Cpu> = all.iter().copied().filter(|c| c.class == best && c.group == 0).collect();
    fast.sort_by_key(|c| c.index);
    let mut cores: Vec<u8> = fast.iter().map(|c| c.core).collect();
    cores.sort_unstable();
    cores.dedup();
    if cores.len() < 8 {
        return Err(format!("Needs a processor with at least 8 fast cores. This one has {}, and the game needs them all.", cores.len()));
    }
    if fast.iter().any(|c| c.cache != fast[0].cache) {
        return Err("This processor has two halves. Its own driver already picks the right one for games.".into());
    }
    let first = all.iter().find(|c| c.index == 0 && c.group == 0).map(|c| c.core);
    let mut used = std::collections::BTreeSet::new();
    Ok(fast.iter().filter(|c| Some(c.core) != first && (mode < 2 || used.insert(c.core))).map(|c| c.id).collect())
}

/// One bit per chosen processor.
pub fn mask(all: &[Cpu], ids: &[u32]) -> usize {
    all.iter().filter(|c| c.group == 0 && ids.contains(&c.id)).fold(0, |m, c| m | 1usize.checked_shl(c.index as u32).unwrap_or(0))
}

#[cfg(windows)]
mod real {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::SystemInformation::{GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION};
    use windows_sys::Win32::System::Threading::{GetProcessAffinityMask, GetProcessDefaultCpuSets, OpenProcess, SetProcessAffinityMask, SetProcessDefaultCpuSets, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_LIMITED_INFORMATION};

    pub fn cpus() -> Vec<Cpu> {
        let mut size = 0u32;
        // SAFETY: the first call only asks for the size. The buffer is aligned for the structure, and each entry says how long it is.
        unsafe {
            GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut size, 0 as HANDLE, 0);
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            if buf.is_empty() || GetSystemCpuSetInformation(buf.as_mut_ptr().cast(), size, &mut size, 0 as HANDLE, 0) == 0 {
                return Vec::new();
            }
            let (start, mut at, mut out) = (buf.as_ptr().cast::<u8>(), 0usize, Vec::new());
            while at + std::mem::size_of::<SYSTEM_CPU_SET_INFORMATION>() <= size as usize {
                let e = &*start.add(at).cast::<SYSTEM_CPU_SET_INFORMATION>();
                if e.Size == 0 {
                    break;
                }
                if e.Type == 0 {
                    let c = e.Anonymous.CpuSet;
                    out.push(Cpu { id: c.Id, group: c.Group, index: c.LogicalProcessorIndex, core: c.CoreIndex, cache: c.LastLevelCacheIndex, class: c.EfficiencyClass });
                }
                at += e.Size as usize;
            }
            out
        }
    }

    /// An empty list gives the choice back to Windows.
    pub fn give(pid: u32, ids: &[u32]) -> bool {
        // SAFETY: the handle is checked and closed once, and the list lives until the call returns.
        unsafe {
            let p = OpenProcess(PROCESS_SET_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return false;
            }
            let ok = SetProcessDefaultCpuSets(p, if ids.is_empty() { std::ptr::null() } else { ids.as_ptr() }, ids.len() as u32) != 0;
            CloseHandle(p);
            ok
        }
    }

    /// Which processors a program and everything it starts from now on may use. 0 means all of them.
    pub fn allow(pid: u32, mask: usize) -> bool {
        // SAFETY: the handle is checked and closed once.
        unsafe {
            let p = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return false;
            }
            let (mut now, mut all) = (0usize, 0usize);
            let ok = GetProcessAffinityMask(p, &mut now, &mut all) != 0 && {
                let want = if mask == 0 { all } else { mask & all };
                want != 0 && (want == now || SetProcessAffinityMask(p, want) != 0)
            };
            CloseHandle(p);
            ok
        }
    }

    pub fn allowed(pid: u32) -> Option<usize> {
        // SAFETY: as above.
        unsafe {
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return None;
            }
            let (mut now, mut all) = (0usize, 0usize);
            let ok = GetProcessAffinityMask(p, &mut now, &mut all) != 0;
            CloseHandle(p);
            ok.then_some(now)
        }
    }

    /// What a program has now. For the tests.
    pub fn given(pid: u32) -> Option<Vec<u32>> {
        // SAFETY: as above, with room for every processor.
        unsafe {
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return None;
            }
            let (mut ids, mut n) = (vec![0u32; 1024], 0u32);
            let ok = GetProcessDefaultCpuSets(p, ids.as_mut_ptr(), ids.len() as u32, &mut n) != 0;
            CloseHandle(p);
            ids.truncate(n as usize);
            ok.then_some(ids)
        }
    }
}
#[cfg(windows)]
pub use real::*;

/// Why this PC cannot use it.
pub fn problem() -> Option<String> {
    #[cfg(windows)]
    return choose(&cpus(), 1).err();
    #[cfg(not(windows))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `threads` per core, one id per processor from 100.
    fn pc(cores: u8, threads: u8, slow: u8, halves: u8) -> Vec<Cpu> {
        let mut v = Vec::new();
        for c in 0..cores {
            for _ in 0..threads {
                let i = v.len() as u8;
                v.push(Cpu { id: 100 + i as u32, group: 0, index: i, core: c * threads, cache: c / cores.div_ceil(halves), class: (slow > 0) as u8 });
            }
        }
        for _ in 0..slow {
            let i = v.len() as u8;
            v.push(Cpu { id: 100 + i as u32, group: 0, index: i, core: i, cache: 0, class: 0 });
        }
        v
    }

    #[test]
    fn the_first_core_is_left_to_windows() {
        let ryzen = pc(8, 2, 0, 1);
        assert_eq!(choose(&ryzen, 1).unwrap(), (102..116).collect::<Vec<_>>());
        assert_eq!(choose(&ryzen, 2).unwrap(), [102, 104, 106, 108, 110, 112, 114]);
        assert_eq!(mask(&ryzen, &choose(&ryzen, 1).unwrap()), 0xFFFC);
        assert_eq!(mask(&ryzen, &choose(&ryzen, 2).unwrap()), 0x5554);
        // Slow cores of an Intel processor are not used either.
        assert_eq!(choose(&pc(8, 2, 16, 1), 2).unwrap(), [102, 104, 106, 108, 110, 112, 114]);
    }

    #[test]
    fn processors_where_it_would_hurt_are_refused() {
        for p in [pc(6, 2, 0, 1), pc(4, 1, 0, 1), pc(6, 2, 8, 1), pc(16, 2, 0, 2), vec![]] {
            assert!(choose(&p, 1).is_err());
        }
    }
}
