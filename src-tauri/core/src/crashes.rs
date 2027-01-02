//! Looks in Windows' own log for times the graphics driver stopped working.

use crate::types::Shell;

/// `Display` 4101: the driver stopped and was started again. `nvlddmkm` 153: NVIDIA's driver had to reset the card.
const SCRIPT: &str = "$from=(Get-Date).AddDays(-3); \
$e=@(Get-WinEvent -FilterHashtable @{LogName='System';ProviderName='Display';Id=4101;StartTime=$from} -ErrorAction SilentlyContinue)\
+@(Get-WinEvent -FilterHashtable @{LogName='System';ProviderName='nvlddmkm';Id=153;StartTime=$from} -ErrorAction SilentlyContinue); \
$e | Where-Object { $_ } | ForEach-Object { ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds() }; exit 0";

/// `Kernel-Power` 41: the PC stopped without shutting down, as after a freeze or a power cut.
const STOPS: &str = "$from=(Get-Date).AddDays(-30); Get-WinEvent -FilterHashtable @{LogName='System';ProviderName='Microsoft-Windows-Kernel-Power';Id=41;StartTime=$from} -ErrorAction SilentlyContinue | ForEach-Object { ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds() }; exit 0";

/// When the whole PC stopped without warning during the last month, in milliseconds since 1970.
pub fn hard_stops(sh: &dyn Shell) -> Result<Vec<u64>, String> {
    Ok(parse(&sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", STOPS], 60)?.stdout))
}

fn parse(text: &str) -> Vec<u64> {
    let mut t: Vec<u64> = text.lines().filter_map(|l| l.trim().parse().ok()).collect();
    t.sort_unstable();
    // One crash can be written down several times.
    t.dedup_by(|later, first| *later - *first < 60_000);
    t
}

/// When it happened during the last three days, in milliseconds since 1970, oldest first.
pub fn graphics(sh: &dyn Shell) -> Result<Vec<u64>, String> {
    let o = sh.run_within("powershell", &["-NoProfile", "-NonInteractive", "-Command", SCRIPT], 60)?;
    Ok(parse(&o.stdout))
}

#[cfg(test)]
mod tests {
    #[test]
    fn several_lines_about_one_crash_are_one() {
        assert_eq!(super::parse("1000000\r\n\r\n1002000\r\nnonsense\r\n900000\r\n5000000\r\n"), [900_000, 1_000_000, 5_000_000]);
        assert!(super::parse("").is_empty());
    }
}
