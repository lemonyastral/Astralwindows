//! Runs against the REAL Windows registry and powercfg. Only compiled on Windows (CI: windows-latest).
//! Every test records what Windows looked like first and checks that undo puts it back exactly.
#![cfg(windows)]

use astral_core::log::{self, LoggedRegistry, LoggedShell};
use astral_core::native;
use astral_core::real::{ForcedRegistry, WinRegistry, WinShell};
use astral_core::tweaks::{service_ops, Action, Catalogue, RegOp};
use astral_core::{Engine, Hive, RawVal, Registry};
use std::path::PathBuf;

fn journal(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("astral-it-{name}-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

/// The same layers as the app uses.
fn engine(name: &str) -> Engine<LoggedRegistry<ForcedRegistry>, LoggedShell<WinShell>> {
    Engine::new(LoggedRegistry(ForcedRegistry), LoggedShell(WinShell), journal(name), Catalogue::embedded().expect("catalogue must be valid"))
}

fn all_ops(cat: &Catalogue) -> Vec<RegOp> {
    let mut v = Vec::new();
    for t in &cat.tweaks {
        match &t.action {
            Action::Registry(ops) => v.extend(ops.iter().cloned()),
            Action::Choice(opts) => opts.iter().for_each(|o| v.extend(o.ops.iter().cloned())),
            Action::Service(defs) => v.extend(service_ops(defs)),
            _ => {}
        }
    }
    astral_core::tweaks::on_this_pc(&WinRegistry, &v)
}

fn snapshot(ops: &[RegOp]) -> Vec<(Hive, String, String, Option<RawVal>)> {
    ops.iter().map(|o| (o.hive, o.key.clone(), o.name.clone(), WinRegistry.read(o.hive, &o.key, &o.name).expect("read"))).collect()
}

#[test]
fn every_registry_tweak_applies_and_undoes_exactly() {
    let cat = Catalogue::embedded().unwrap();
    let ops = all_ops(&cat);
    let before = snapshot(&ops);
    let mut eng = engine("registry");
    // The test machine has no X3D processor, Steam or Radeon card. What shows that they are there is put in for a while.
    let mut stand_ins = Vec::new();
    for id in ["x3d-games", "steam-graphics", "nvidia-telemetry"] {
        let n = cat.find(id).unwrap().needs.clone().unwrap();
        if WinRegistry.read(n.hive, &n.key, &n.name).unwrap().is_none() {
            assert!(eng.set(id, true).is_err(), "{id}: must be refused without it");
            WinRegistry.write(n.hive, &n.key, &n.name, &RawVal::Dword(4)).unwrap();
            stand_ins.push(n);
        }
    }

    // Two games that Windows has noticed. One already has a choice of its own that must stay.
    let noticed = ["System\\GameConfigStore\\Children\\astral-test-1", "System\\GameConfigStore\\Children\\astral-test-2"];
    let chosen = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
    for (key, path) in noticed.iter().zip(["C:\\Astral test\\one.exe", "C:\\Astral test\\two.exe"]) {
        WinRegistry.write(Hive::Hkcu, key, "MatchedExeFullPath", &RawVal::Str(path.into())).unwrap();
    }
    WinRegistry.write(Hive::Hkcu, chosen, "C:\\Astral test\\two.exe", &RawVal::Str("AutoHDREnable=0;GpuPreference=1;".into())).unwrap();
    eng.set("game-graphics-card", true).unwrap();
    let value = |n: &str| WinRegistry.read(Hive::Hkcu, chosen, &format!("C:\\Astral test\\{n}.exe")).unwrap();
    assert_eq!(value("one"), Some(RawVal::Str("GpuPreference=2;".into())));
    assert_eq!(value("two"), Some(RawVal::Str("AutoHDREnable=0;GpuPreference=2;".into())));
    eng.set("game-graphics-card", false).unwrap();
    assert_eq!(value("one"), None);
    assert_eq!(value("two"), Some(RawVal::Str("AutoHDREnable=0;GpuPreference=1;".into())));

    for t in &cat.tweaks {
        match &t.action {
            Action::Registry(ops) => {
                let ops = &astral_core::tweaks::on_this_pc(&WinRegistry, ops);
                let lacks = t.needs.as_ref().filter(|n| WinRegistry.read(n.hive, &n.key, &n.name).unwrap().is_none());
                if let Some(n) = lacks {
                    println!("{}: {}", t.id, n.missing);
                    assert!(eng.set(&t.id, true).is_err());
                    continue;
                }
                if ops.is_empty() {
                    println!("{}: no card in this PC has it", t.id);
                    assert!(eng.set(&t.id, true).is_err());
                    continue;
                }
                if t.id.starts_with("network-") {
                    println!("{}: {:?}", t.id, ops.iter().map(|o| (&o.key[o.key.len() - 4..], &o.name)).collect::<Vec<_>>());
                }
                eng.set(&t.id, true).unwrap_or_else(|e| panic!("{}: apply failed: {e}", t.id));
                // Values that are one part of a list are checked through the listing below.
                for o in ops.iter().filter(|o| o.part.is_none()) {
                    let now = WinRegistry.read(o.hive, &o.key, &o.name).unwrap();
                    assert_eq!(now.as_ref(), Some(&o.value), "{}: {} not written", t.id, o.name);
                }
                let listed = eng.list().unwrap().tweaks.into_iter().find(|x| x.id == t.id).unwrap();
                assert!(listed.applied, "{}: should report as applied", t.id);
                eng.set(&t.id, false).unwrap_or_else(|e| panic!("{}: undo failed: {e}", t.id));
            }
            // Needs 8 fast cores, which the test machine does not have.
            Action::Choice(_) if t.id.ends_with("-cores") && astral_core::cores::problem().is_some() => {
                println!("{}: {:?}", t.id, astral_core::cores::problem());
                assert!(eng.set_choice(&t.id, "first").is_err());
            }
            Action::Choice(options) => {
                for o in options {
                    eng.set_choice(&t.id, &o.id).unwrap_or_else(|e| panic!("{}/{}: {e}", t.id, o.id));
                    for op in &o.ops {
                        let now = WinRegistry.read(op.hive, &op.key, &op.name).unwrap();
                        let effective = now.or_else(|| op.default.clone());
                        assert_eq!(effective.as_ref(), Some(&op.value), "{}/{}: {} wrong", t.id, o.id, op.name);
                    }
                }
            }
            Action::Service(_) | Action::Tasks(_) | Action::Command(_) => {
                let info = eng.list().unwrap().tweaks.into_iter().find(|x| x.id == t.id).unwrap();
                if !info.implemented {
                    println!("{}: skipped on this PC: {:?}", t.id, info.unsupported_reason);
                    continue;
                }
                if info.applied {
                    // Already on before Astral touched it: switching it off would change the machine for good.
                    println!("{}: already on, left alone", t.id);
                    continue;
                }
                eng.set(&t.id, true).unwrap_or_else(|e| panic!("{}: apply failed: {e}", t.id));
                assert!(eng.list().unwrap().tweaks.into_iter().find(|x| x.id == t.id).unwrap().applied, "{}: should report as applied", t.id);
                println!("{}: applied", t.id);
                for l in log::since(0).iter().filter(|l| l.text.starts_with("Windows left the task") || l.text.starts_with("Windows keeps the task")) {
                    println!("   {}", l.text);
                }
                eng.set(&t.id, false).unwrap_or_else(|e| panic!("{}: undo failed: {e}", t.id));
                assert!(!eng.list().unwrap().tweaks.into_iter().find(|x| x.id == t.id).unwrap().applied, "{}: should be off after undo", t.id);
            }
            _ => {}
        }
    }

    eng.revert_all().expect("revert_all");
    assert_eq!(snapshot(&ops), before, "Windows registry is not back to how it was");
    WinRegistry.delete(Hive::Hkcu, chosen, "C:\\Astral test\\two.exe").unwrap();
    for key in noticed {
        WinRegistry.delete_key(Hive::Hkcu, key).unwrap();
    }
    for n in stand_ins {
        WinRegistry.delete(n.hive, &n.key, &n.name).unwrap();
    }
}

#[test]
fn undo_all_works_from_journal_alone() {
    let cat = Catalogue::embedded().unwrap();
    let ops = all_ops(&cat);
    let before = snapshot(&ops);
    let path = journal("journal-only");
    let id = cat.tweaks.iter().find(|t| matches!(t.action, Action::Registry(_))).unwrap().id.clone();
    {
        let mut e = Engine::new(WinRegistry, WinShell, path.clone(), Catalogue::embedded().unwrap());
        e.set(&id, true).unwrap();
    }
    // A fresh engine, as after restarting the app.
    let mut e2 = Engine::new(WinRegistry, WinShell, path, Catalogue::embedded().unwrap());
    let undone = e2.revert_all().unwrap();
    assert!(!undone.is_empty());
    assert_eq!(snapshot(&ops), before);
}

#[test]
fn power_plan_and_game_mode_on_real_windows() {
    let mut eng = engine("power");
    let power = Catalogue::embedded().unwrap().tweaks.into_iter().find(|t| matches!(t.action, Action::PowerPlan)).unwrap();
    match eng.set(&power.id, true) {
        Ok(()) => {
            println!("power plan: applied");
            eng.set(&power.id, false).expect("power plan undo");
        }
        Err(e) => println!("power plan: not applied on this machine: {e}"),
    }
    let running = |n: &str| ps(&format!("(Get-Service {n} -ErrorAction SilentlyContinue).Status; exit 0")).contains("Running");
    // The runner ships with these off. Start whichever can be started, so there is something to pause.
    let original = ps("Get-Service SysMain, WSearch -ErrorAction SilentlyContinue | ForEach-Object { $_.Name + '|' + $_.StartType }; exit 0");
    ps("foreach ($n in 'SysMain','WSearch') { Set-Service $n -StartupType Manual -ErrorAction SilentlyContinue; Start-Service $n -ErrorAction SilentlyContinue }; exit 0");
    let before: Vec<bool> = ["SysMain", "WSearch"].iter().map(|n| running(n)).collect();
    println!("SysMain, WSearch running before Game Mode: {before:?}");
    eng.game_mode_start().expect("game mode start");
    std::thread::sleep(std::time::Duration::from_secs(5));
    let during: Vec<bool> = ["SysMain", "WSearch"].iter().map(|n| running(n)).collect();
    println!("SysMain, WSearch running during Game Mode: {during:?}");
    assert!(before.iter().any(|b| *b), "at least one service must be running for this test to mean anything");
    assert!(eng.game_mode_active().unwrap());
    eng.game_mode_stop().expect("game mode stop");
    std::thread::sleep(std::time::Duration::from_secs(3));
    let after: Vec<bool> = ["SysMain", "WSearch"].iter().map(|n| running(n)).collect();
    assert_eq!(before, after, "Game Mode must leave the services as it found them");
    assert!(during.iter().zip(&before).any(|(d, b)| *b && !*d), "nothing was actually paused");
    for line in original.lines() {
        if let Some((name, start)) = line.trim().split_once('|') {
            ps(&format!("Stop-Service {name} -Force -ErrorAction SilentlyContinue; Set-Service {name} -StartupType {start} -ErrorAction SilentlyContinue; exit 0"));
        }
    }
    assert!(!eng.game_mode_active().unwrap());
    eng.revert_all().unwrap();
}

#[test]
fn restore_point_reports_honestly() {
    let eng = engine("restore");
    // CI runners are Windows Server, which has no System Restore, so an explained error is correct there.
    // On a normal Windows 11 PC this should create a point. Either way it must not crash.
    match eng.create_restore_point() {
        Ok(r) => println!("restore point created={} message={}", r.created, r.message),
        Err(e) => {
            println!("restore point not available here: {e}");
            assert!(!e.trim().is_empty());
        }
    }
}

// ---------- cleaner and sensors ----------

use astral_core::junk::Cleaner;
use astral_core::regclean::RegCleaner;
use astral_core::sensors;
use std::time::{Duration, SystemTime};

fn real_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn real_exists(p: &str) -> bool {
    std::path::Path::new(p).exists()
}

#[test]
fn junk_cleaner_on_a_real_folder_and_a_real_scan() {
    // Sandbox: point %TEMP% at our own folder so the runner's real temp files are not touched.
    let root = std::env::temp_dir().join(format!("astral-it-junk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let temp = root.join("temp");
    std::fs::create_dir_all(temp.join("sub")).unwrap();
    let old = SystemTime::now() - Duration::from_secs(3 * 86_400);
    let mk = |p: std::path::PathBuf, size: u64, t: SystemTime| {
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(size).unwrap();
        f.set_modified(t).unwrap();
        p
    };
    let a = mk(temp.join("old.tmp"), 1000, old);
    let b = mk(temp.join("sub").join("deep.tmp"), 500, old);
    let fresh = mk(temp.join("fresh.tmp"), 700, SystemTime::now());
    let ro = mk(temp.join("readonly.tmp"), 10, old);
    let mut perm = std::fs::metadata(&ro).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&ro, perm).unwrap();
    let target = root.join("precious");
    std::fs::create_dir_all(&target).unwrap();
    let precious = mk(target.join("keep.txt"), 5, old);
    // A junction must not be followed. mklink /J needs no special rights.
    let status = std::process::Command::new("cmd").args(["/C", "mklink", "/J", temp.join("junction").to_str().unwrap(), target.to_str().unwrap()]).output().unwrap();
    assert!(status.status.success(), "could not create a junction for the test");

    let env = |n: &str| if n == "TEMP" { Some(temp.to_string_lossy().into_owned()) } else { real_env(n) };
    let c = Cleaner::new(&env, &WinShell);
    let scan = c.scan();
    let item = scan.iter().find(|i| i.id == "user-temp").unwrap();
    assert_eq!((item.files, item.bytes), (3, 1510), "old, deep and read-only files count; the fresh one and the junction do not");

    let r = c.clean(&["user-temp".to_string()]).unwrap();
    assert_eq!(r.removed_files, 3, "{r:?}");
    assert!(!a.exists() && !b.exists() && !ro.exists());
    assert!(fresh.exists());
    assert!(precious.exists(), "the junction target must never be touched");
    println!("junk: {:?}", r);

    // The real scan over this machine's own folders must work and must not crash. It only counts.
    let real = Cleaner::new(&real_env, &WinShell).scan();
    for i in &real {
        println!("junk scan: {:<18} {:>8} files {:>12} bytes", i.id, i.files, i.bytes);
    }
    assert_eq!(real.len(), astral_core::junk::CATEGORIES.len());
    let _ = std::process::Command::new("cmd").args(["/C", "rmdir", temp.join("junction").to_str().unwrap()]).output();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn registry_cleaner_finds_removes_and_restores_on_real_registry() {
    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APPS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\astral-test-gone.exe";
    const MUI: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache";
    let mui_name = "C:\\AstralTestGone\\old.exe.FriendlyAppName";
    let mut reg = WinRegistry;
    reg.write(Hive::Hkcu, RUN, "AstralTestDead", &RawVal::ExpandStr("C:\\AstralTestGone\\dead.exe /x".into())).unwrap();
    reg.write(Hive::Hkcu, APPS, "", &RawVal::Str("C:\\AstralTestGone\\gone.exe".into())).unwrap();
    reg.write(Hive::Hkcu, APPS, "Path", &RawVal::ExpandStr("%SystemRoot%\\x".into())).unwrap();
    reg.write(Hive::Hkcu, MUI, mui_name, &RawVal::Str("Old".into())).unwrap();

    let dir = std::env::temp_dir().join(format!("astral-it-regbackup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let c = RegCleaner { env: &real_env, exists: &real_exists, backup_dir: dir.clone(), now_secs: 1_700_000_000 };
    let found = c.scan(&reg).unwrap();
    println!("registry scan found {} real issue(s) on this machine", found.len());
    for i in &found {
        println!("  issue [{}] {}\\{} value={:?} -> missing {}", i.check, i.hive.short(), i.key, i.value, i.missing);
    }
    let windir = std::env::var("SystemRoot").unwrap().to_lowercase();
    assert!(found.iter().all(|i| !i.missing.to_lowercase().starts_with(&windir)), "nothing inside the Windows folder may ever be reported");
    let mine: Vec<_> = found.iter().filter(|i| i.missing.contains("AstralTestGone")).collect();
    assert_eq!(mine.len(), 3, "should find the three test entries, found: {mine:?}");

    let ids: Vec<String> = mine.iter().map(|i| i.id.clone()).collect();
    let r = c.clean(&mut reg, &ids).unwrap();
    assert_eq!(r.removed, 3);
    assert_eq!(reg.read(Hive::Hkcu, RUN, "AstralTestDead").unwrap(), None);
    assert_eq!(reg.read(Hive::Hkcu, APPS, "").unwrap(), None);
    assert_eq!(reg.read(Hive::Hkcu, MUI, mui_name).unwrap(), None);
    assert!(reg.list_subkeys(Hive::Hkcu, "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths").unwrap().iter().all(|k| k != "astral-test-gone.exe"), "the whole key must be gone");

    let backups = c.backups();
    assert_eq!(backups.len(), 1);
    assert_eq!(c.restore(&mut reg, &backups[0].file).unwrap(), 3);
    assert_eq!(reg.read(Hive::Hkcu, RUN, "AstralTestDead").unwrap(), Some(RawVal::ExpandStr("C:\\AstralTestGone\\dead.exe /x".into())), "expandable string must come back with its type");
    assert_eq!(reg.read(Hive::Hkcu, APPS, "").unwrap(), Some(RawVal::Str("C:\\AstralTestGone\\gone.exe".into())));
    assert_eq!(reg.read(Hive::Hkcu, APPS, "Path").unwrap(), Some(RawVal::ExpandStr("%SystemRoot%\\x".into())));
    assert_eq!(reg.read(Hive::Hkcu, MUI, mui_name).unwrap(), Some(RawVal::Str("Old".into())));

    // Tidy up the test entries.
    reg.delete(Hive::Hkcu, RUN, "AstralTestDead").unwrap();
    reg.delete(Hive::Hkcu, MUI, mui_name).unwrap();
    reg.delete(Hive::Hkcu, APPS, "").unwrap();
    reg.delete(Hive::Hkcu, APPS, "Path").unwrap();
    reg.delete_key(Hive::Hkcu, APPS).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sensors_report_what_this_machine_has_without_crashing() {
    let info = sensors::read_hardware_info(&WinShell).expect("hardware info must be readable");
    println!("hardware: {info:?}");
    assert!(!info.cpu.name.is_empty(), "CPU name missing");
    assert!(info.cpu.threads > 0);
    println!("cpu temp: {:?}", sensors::read_cpu_temp(&WinShell));
    println!("gpus: {:?}", sensors::read_gpus(&WinShell));
    for _ in 0..3 {
        let started = std::time::Instant::now();
        let (mhz, gpus) = sensors::read_live(&WinShell);
        println!("live: {mhz:?} MHz, {gpus:?}, {} ms", started.elapsed().as_millis());
        assert!(gpus.iter().all(|g| g.usage_pct.is_none_or(|u| (0.0..=100.0).contains(&u))));
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
    println!("shared: {:?}", sensors::read_shared());
    println!("makers' libraries: {:?}", astral_core::gpu_heat::read(&sensors::read_live(&WinShell).1));
    // Each library is looked for, also when this PC has no such card.
    for name in ["NVIDIA GeForce RTX 5090", "AMD Radeon RX 9070 XT", "Intel(R) Arc(TM) B580 Graphics"] {
        let g = [sensors::GpuReading { name: name.into(), ..Default::default() }];
        println!("{name}: {:?}", astral_core::gpu_heat::read(&g));
    }
}

/// Installs the real driver and runs the real modules. A virtual PC hides most sensors, so only the way there is certain.
#[test]
fn the_sensor_driver_installs_and_takes_the_modules() {
    use astral_core::chip;
    if std::env::var_os("ASTRAL_SENSORS").is_none() {
        return;
    }
    assert_eq!(chip::driver_state(&WinRegistry), "missing");
    assert!(chip::read().is_none());
    println!("install: {:?}", chip::install());
    assert_eq!(chip::driver_state(&WinRegistry), "ready");
    chip::rest(0);
    for _ in 0..3 {
        let started = std::time::Instant::now();
        println!("sensors: {:?}, sticks {:?}, {} ms", chip::read(), chip::loaded(), started.elapsed().as_millis());
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    assert!(chip::loaded().is_some(), "the driver did not take the module");
    assert!(chip::takes_nvidia_module(), "the driver did not take the module for RTX 50");
    println!("hot spot of a card that is not there: {:?}", chip::blackwell_hot(1, 0));
    // Azure answers 0 to every sensor, which must not be shown as a temperature.
    assert_ne!(chip::read().and_then(|r| r.cpu_temp_c), Some(100.0));
}

/// Shares numbers the way MSI Afterburner does, and reads them back through Windows.
#[test]
fn readings_shared_by_another_program_are_found() {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE};
    let mut b = b"MHAM".to_vec();
    for v in [0x20000u32, 32, 1, 1324, 0, 0, 0] {
        b.extend(v.to_le_bytes());
    }
    let mut e = b"CPU temperature".to_vec();
    e.resize(1300, 0);
    e.extend(57.0f32.to_le_bytes());
    e.resize(1324, 0);
    b.extend(e);
    assert_eq!(sensors::read_shared(), sensors::Shared::default());
    let name: Vec<u16> = "MAHMSharedMemory\0".encode_utf16().collect();
    // SAFETY: the view is as big as the data, and is closed after the reading.
    unsafe {
        let h = CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, b.len() as u32, name.as_ptr());
        let view = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, b.len());
        std::ptr::copy_nonoverlapping(b.as_ptr(), view.Value as *mut u8, b.len());
        let got = sensors::read_shared();
        UnmapViewOfFile(view);
        CloseHandle(h);
        assert_eq!((got.cpu_temp_c, got.source.as_deref()), (Some(57.0), Some("MSI Afterburner")));
    }
    assert_eq!(sensors::read_shared(), sensors::Shared::default(), "gone when the program closes");
}

// ---------- scheduled tasks and services, on tasks and services we create ourselves ----------

fn ps(script: &str) -> String {
    let out = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", script]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn task_state(name: &str) -> String {
    ps(&format!("(Get-ScheduledTask -TaskPath '\\AstralTest\\' -TaskName '{name}').State"))
}

#[test]
fn scheduled_tasks_can_be_disabled_and_restored_for_real() {
    ps("foreach ($n in 'On','Off') { Unregister-ScheduledTask -TaskPath '\\AstralTest\\' -TaskName $n -Confirm:$false -ErrorAction SilentlyContinue }");
    ps("$a = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument '/c exit'; $t = New-ScheduledTaskTrigger -Once -At (Get-Date).AddYears(1); \
        Register-ScheduledTask -TaskPath '\\AstralTest\\' -TaskName 'On' -Action $a -Trigger $t | Out-Null; \
        Register-ScheduledTask -TaskPath '\\AstralTest\\' -TaskName 'Off' -Action $a -Trigger $t | Out-Null; \
        Disable-ScheduledTask -TaskPath '\\AstralTest\\' -TaskName 'Off' | Out-Null");
    assert_eq!(task_state("On"), "Ready");
    assert_eq!(task_state("Off"), "Disabled");

    let json = r#"{ "categories": ["Privacy"], "tweaks": [ { "id": "astral-test", "title": "Astral test tasks", "sub": "s", "category": "Privacy", "kind": "tasks",
        "tasks": [ "\\AstralTest\\On", "\\AstralTest\\Off", "\\AstralTest\\DoesNotExist" ] } ] }"#;
    let mut eng = Engine::new(WinRegistry, WinShell, journal("tasks"), Catalogue::parse(json).unwrap());
    let info = |e: &Engine<WinRegistry, WinShell>| e.list().unwrap().tweaks.remove(0);
    assert!(info(&eng).implemented, "{:?}", info(&eng).unsupported_reason);
    assert!(!info(&eng).applied);

    eng.set("astral-test", true).expect("disable tasks");
    assert_eq!(task_state("On"), "Disabled", "the task must really be disabled in Windows");
    assert!(info(&eng).applied);

    eng.set("astral-test", false).expect("enable tasks");
    assert_eq!(task_state("On"), "Ready", "enabled before, so enabled again");
    assert_eq!(task_state("Off"), "Disabled", "disabled by the user before Astral, so it stays disabled");

    // And through "undo all", from the journal alone.
    eng.set("astral-test", true).unwrap();
    assert_eq!(eng.revert_all().unwrap(), vec!["astral-test".to_string()]);
    assert_eq!(task_state("On"), "Ready");
    assert_eq!(task_state("Off"), "Disabled");

    ps("foreach ($n in 'On','Off') { Unregister-ScheduledTask -TaskPath '\\AstralTest\\' -TaskName $n -Confirm:$false -ErrorAction SilentlyContinue }");
}

#[test]
fn a_real_service_can_be_disabled_stopped_and_restored() {
    // A throwaway service that runs for a while, so stopping it is observable.
    let name = "AstralTestSvc";
    ps(&format!("sc.exe stop {name} | Out-Null; sc.exe delete {name} | Out-Null"));
    let create = ps(&format!("sc.exe create {name} binPath= \"C:\\Windows\\System32\\svchost.exe\" start= demand | Out-String"));
    println!("create: {create}");
    let json = format!(r#"{{ "categories": ["Performance"], "tweaks": [ {{ "id": "astral-svc", "title": "Astral test service", "sub": "s", "category": "Performance", "kind": "service",
        "services": [ {{ "name": "{name}", "start": "disabled", "default": "manual" }} ] }} ] }}"#);
    let mut eng = Engine::new(WinRegistry, WinShell, journal("svc"), Catalogue::parse(&json).unwrap());
    let start = || WinRegistry.read(Hive::Hklm, &format!("SYSTEM\\CurrentControlSet\\Services\\{name}"), "Start").unwrap();
    assert_eq!(start(), Some(RawVal::Dword(3)));
    assert!(eng.list().unwrap().tweaks[0].implemented);

    eng.set("astral-svc", true).expect("disable service");
    assert_eq!(start(), Some(RawVal::Dword(4)));
    assert!(eng.list().unwrap().tweaks[0].applied);
    assert!(ps(&format!("(Get-CimInstance Win32_Service -Filter \"Name='{name}'\").StartMode")).eq_ignore_ascii_case("Disabled"), "Windows itself must see it as disabled");

    eng.set("astral-svc", false).expect("restore service");
    assert_eq!(start(), Some(RawVal::Dword(3)));
    assert!(ps(&format!("(Get-CimInstance Win32_Service -Filter \"Name='{name}'\").StartMode")).eq_ignore_ascii_case("Manual"));

    ps(&format!("sc.exe delete {name} | Out-Null"));
}

// ---------- startup apps, DNS, debloat scan and benchmark ----------

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

#[test]
fn startup_app_can_be_switched_off_and_on_and_undone_for_real() {
    use astral_core::startup;
    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
    let name = "AstralTestStartup";
    let mut reg = WinRegistry;
    reg.write(Hive::Hkcu, RUN, name, &RawVal::Str("C:\\Windows\\System32\\notepad.exe".into())).unwrap();
    let approved_before = reg.read(Hive::Hkcu, APPROVED, name).unwrap();
    assert_eq!(approved_before, None);

    let mut eng = engine("startup");
    let id = format!("run-user|{name}");
    let items = eng.startup_list(&env).unwrap();
    let me = items.iter().find(|i| i.id == id).expect("test entry must be listed");
    assert!(me.enabled);

    let items = eng.startup_set(&env, &id, false).unwrap();
    assert!(!items.iter().find(|i| i.id == id).unwrap().enabled);
    match reg.read(Hive::Hkcu, APPROVED, name).unwrap() {
        Some(RawVal::Binary(b)) => assert_eq!(b[0], 3, "Windows reads a first byte of 3 as disabled"),
        other => panic!("expected binary StartupApproved value, got {other:?}"),
    }
    let items = eng.startup_set(&env, &id, true).unwrap();
    assert!(items.iter().find(|i| i.id == id).unwrap().enabled);

    eng.startup_set(&env, &id, false).unwrap();
    eng.revert_all().unwrap();
    assert_eq!(reg.read(Hive::Hkcu, APPROVED, name).unwrap(), None, "undo must restore the original (absent) value");
    assert!(!startup::is_disabled(&None));

    reg.delete(Hive::Hkcu, RUN, name).unwrap();
}

#[test]
fn dns_can_be_read_changed_and_restored_on_real_adapters() {
    let mut eng = engine("dns");
    let before = eng.network_info().expect("network info must be readable");
    println!("adapters: {before:?}");
    if before.adapters.is_empty() {
        println!("no connected adapter on this machine, nothing to change");
        return;
    }
    let after = eng.dns_set("cloudflare").expect("dns must be settable");
    assert_eq!(after.current, "cloudflare");
    eng.revert_all().unwrap();
    let restored = eng.network_info().unwrap();
    assert_eq!(restored.adapters.iter().map(|a| (a.guid.clone(), a.automatic, a.servers.clone())).collect::<Vec<_>>(), before.adapters.iter().map(|a| (a.guid.clone(), a.automatic, a.servers.clone())).collect::<Vec<_>>(), "DNS must be exactly as before");
}

#[test]
fn debloat_scan_runs_on_real_windows_and_only_lists_catalogue_apps() {
    use astral_core::debloat::{scan, Apps};
    let apps = Apps::embedded().unwrap();
    let found = scan(&apps, &WinShell).expect("scan must work");
    println!("removable apps found: {:?}", found.iter().map(|a| &a.id).collect::<Vec<_>>());
    for f in &found {
        assert!(apps.apps.iter().any(|a| a.id == f.id));
    }
}

#[test]
fn benchmark_runs_for_real_and_leaves_no_file_behind() {
    use astral_core::bench::{run, Plan};
    let dir = std::env::temp_dir().join(format!("astral-bench-it-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let r = run(Plan::QUICK, &dir, "it", 1, None).unwrap();
    println!("bench: {r:?}");
    assert!(r.cpu_single > 0.0 && r.disk_write_mbs > 0.0);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).ok();
}

/// Windows refuses to let an administrator write to this service. The change the user picked must go through anyway,
/// and the key must stay as protected as it was.
#[test]
fn protected_keys_can_be_changed_and_stay_protected() {
    const KEY: &str = "SYSTEM\\CurrentControlSet\\Services\\TrkWks";
    let Some(before) = WinRegistry.read(Hive::Hklm, KEY, "Start").unwrap() else {
        println!("TrkWks does not exist here");
        return;
    };
    let plain = WinRegistry.write(Hive::Hklm, KEY, "Start", &before);
    println!("plain write: {plain:?}");
    assert!(plain.is_err(), "this test needs a protected key");
    let other = RawVal::Dword(if before == RawVal::Dword(3) { 2 } else { 3 });
    log::scope("Protected key", || {
        ForcedRegistry.write(Hive::Hklm, KEY, "Start", &other)?;
        assert_eq!(WinRegistry.read(Hive::Hklm, KEY, "Start")?, Some(other.clone()));
        ForcedRegistry.write(Hive::Hklm, KEY, "AstralTest", &RawVal::Dword(1))?;
        ForcedRegistry.delete(Hive::Hklm, KEY, "AstralTest")?;
        assert_eq!(WinRegistry.read(Hive::Hklm, KEY, "AstralTest")?, None);
        ForcedRegistry.write(Hive::Hklm, KEY, "Start", &before)
    })
    .expect("the override must work");
    assert_eq!(WinRegistry.read(Hive::Hklm, KEY, "Start").unwrap(), Some(before.clone()));
    assert!(WinRegistry.write(Hive::Hklm, KEY, "Start", &before).is_err(), "the key must still be protected");
    assert!(log::since(0).iter().any(|l| l.text.contains("Windows protects")));
}

#[test]
fn the_console_shows_real_changes_and_repair_works() {
    let mut eng = engine("console");
    let from = log::since(0).last().map(|l| l.id).unwrap_or(0);
    log::scope("Console test", || {
        eng.set("autoplay", true)?;
        eng.set("autoplay", false)
    })
    .unwrap();
    let lines: Vec<String> = log::since(from).into_iter().map(|l| l.text).collect();
    println!("{lines:#?}");
    assert!(lines.iter().any(|l| l.contains("NoDriveTypeAutoRun") && l.ends_with("-> 255")));

    println!("found on a clean runner: {:?}", eng.repair_scan());
    const MOUSE: &str = "SYSTEM\\CurrentControlSet\\Services\\mouclass\\Parameters";
    let before = WinRegistry.read(Hive::Hklm, MOUSE, "MouseDataQueueSize").unwrap();
    WinRegistry.write(Hive::Hklm, MOUSE, "MouseDataQueueSize", &RawVal::Dword(30)).unwrap();
    assert!(eng.repair_scan().iter().any(|f| f.id == "input-buffer"));
    let left = eng.repair_fix(&["input-buffer".to_string()]).unwrap();
    assert!(!left.iter().any(|f| f.id == "input-buffer"));
    match before {
        Some(v) => WinRegistry.write(Hive::Hklm, MOUSE, "MouseDataQueueSize", &v).unwrap(),
        None => WinRegistry.delete(Hive::Hklm, MOUSE, "MouseDataQueueSize").unwrap(),
    }
}

/// An empty key left behind would keep the classic menu on after undo.
#[test]
fn classic_menu_undo_leaves_no_keys() {
    let mut eng = engine("classic-menu");
    let there = || WinRegistry.list_subkeys(Hive::Hkcu, "Software\\Classes\\CLSID").unwrap().iter().any(|k| k.eq_ignore_ascii_case("{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}"));
    if there() {
        return;
    }
    eng.set("classic-menu", true).unwrap();
    assert!(there());
    eng.set("classic-menu", false).unwrap();
    assert!(!there());
}

#[test]
fn mouse_acceleration_changes_at_once() {
    let before = native::mouse_in_use();
    native::use_mouse([6, 10, 1]);
    let mut eng = engine("mouse-now");
    eng.set("mouse-acceleration", true).unwrap();
    assert_eq!(native::mouse_in_use(), [0, 0, 0], "must work without signing out");
    eng.set("mouse-acceleration", false).unwrap();
    println!("mouse before {before:?}, after undo {:?}", native::mouse_in_use());
    native::use_mouse(before);
}

/// The service manager keeps its own copy of the start type. It must follow, or a disabled service can still be started.
#[test]
fn windows_knows_at_once_that_a_service_is_disabled() {
    let start = || ps("(Get-Service Spooler -ErrorAction SilentlyContinue).StartType; exit 0").trim().to_string();
    let before = start();
    println!("Spooler start type: {before}");
    if before.is_empty() || before == "Disabled" {
        return;
    }
    let mut eng = engine("service-now");
    eng.set("print-service", true).unwrap();
    assert_eq!(start(), "Disabled");
    eng.set("print-service", false).unwrap();
    assert_eq!(start(), before);
}

#[test]
fn native_calls_answer_sensibly() {
    assert!(native::is_elevated(), "the CI runner is an administrator");
    assert_eq!(native::other_user(), None);
    assert!(native::system_program("sc").unwrap().is_file());
    assert!(native::system_program("powershell").unwrap().is_file());
    assert!(native::system_program("nothing-like-this").is_none());
    assert!(native::system_program("..\\sc").is_none());
    assert_eq!(native::decode_output("Trådlös".as_bytes()), "Trådlös");
    // 0x86 is "å" in the code pages Western Windows uses, and is not valid UTF-8.
    let old = native::decode_output(b"Tr\x86dl");
    println!("old code page: {old}");
    assert!(!old.contains('\u{fffd}'));
    let screens = native::displays();
    println!("screens: {screens:?}");
    assert!(screens.iter().all(|d| d.max_hz >= d.hz && d.width > 0));
}

/// Asks GitHub for real. When a release exists, it is downloaded and checked, but not started.
#[cfg(windows)]
#[test]
fn updates_come_from_github() {
    use astral_core::update;
    match update::check("0.0.1") {
        Ok(None) => println!("no public release yet"),
        Ok(Some(u)) => {
            let dir = std::env::temp_dir().join("astral-update-real");
            let mut seen = 0;
            update::download(&u, &dir, |n| seen = n).expect("download and checksum");
            assert_eq!(seen, u.bytes);
            println!("version {} downloaded and checked, {} bytes", u.version, u.bytes);
            assert_eq!(update::check("999.0.0"), Ok(None));
            let _ = std::fs::remove_dir_all(dir);
        }
        // Build machines share an address, and GitHub limits questions per address.
        Err(e) => assert!(e.contains("too many questions"), "{e}"),
    }
}

#[cfg(windows)]
#[test]
fn installed_programs_are_listed_and_readable() {
    use astral_core::{programs, real::WinRegistry};
    let var = |n: &str| std::env::var(n).ok();
    let list = programs::scan(&WinRegistry, &var).unwrap();
    let locked: Vec<_> = list.iter().filter(|p| p.locked.is_some()).map(|p| (&p.name, &p.locked)).collect();
    println!("{} programs, cannot be uninstalled here: {locked:?}", list.len());
    assert!(list.len() > 5 && locked.len() * 4 < list.len());
    assert!(list.iter().all(|p| programs::is_installed(&WinRegistry, &p.id)));
}

/// Installs a small program for real, uninstalls it the way Astral does, and moves its leftovers to the recycle bin.
#[cfg(windows)]
#[test]
fn a_program_and_its_leftovers_go_away() {
    use astral_core::real::{WinRegistry, WinShell};
    use astral_core::{programs, Hive, RawVal, Registry};
    let root = std::env::temp_dir().join("astral-uninstall");
    let dir = root.join("Astral Test Program");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("left.txt"), b"left").unwrap();
    // reg.exe plays the uninstaller: it removes the entry from Windows' list.
    let tool = dir.join("uninstall me.exe");
    std::fs::copy(native::system_program("reg").unwrap(), &tool).unwrap();
    let key = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\AstralTest";
    let mut reg = WinRegistry;
    for (n, v) in [
        ("DisplayName", "Astral Test Program 1.2".to_string()),
        ("InstallLocation", dir.display().to_string()),
        // Without quotes on purpose, as many programs do.
        ("UninstallString", format!("{} delete \"HKLM\\{key}\" /f", tool.display())),
    ] {
        reg.write(Hive::Hklm, key, n, &RawVal::Str(v)).unwrap();
    }
    let var = |n: &str| std::env::var(n).ok();
    let all = programs::scan(&reg, &var).unwrap();
    let p = all.iter().find(|p| p.name == "Astral Test Program 1.2").unwrap().clone();
    programs::start(&p, &WinShell).unwrap();
    for _ in 0..40 {
        if !programs::is_installed(&reg, &p.id) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    assert!(!programs::is_installed(&reg, &p.id), "the uninstaller ran");
    let left = programs::leftovers(&p, &all, &[(root.clone(), false)]);
    println!("left: {left:?}");
    assert_eq!(left.len(), 1);
    native::recycle(std::path::Path::new(&left[0].path)).unwrap();
    assert!(!dir.exists());
    let _ = std::fs::remove_dir_all(root);
}

#[cfg(windows)]
#[test]
fn without_an_nvidia_card_the_reason_is_told() {
    match astral_core::nvidia::Driver::open() {
        Ok(_) => println!("this machine has an NVIDIA driver"),
        Err(e) => {
            println!("{e}");
            assert!(!e.is_empty());
        }
    }
}

/// Uninstalls Edge for real. Only on a machine that is thrown away afterwards.
#[cfg(windows)]
#[test]
fn edge_goes_and_webview2_stays() {
    use astral_core::edge::{self, Places};
    use astral_core::real::{WinRegistry, WinShell};
    use astral_core::{Hive, Registry};
    if std::env::var("ASTRAL_REMOVE_EDGE").as_deref() != Ok("1") {
        return println!("skipped, ASTRAL_REMOVE_EDGE is not 1");
    }
    let p = Places::from_env(&|n| std::env::var(n).ok()).unwrap();
    let before = p.status(vec![]);
    println!("before: {before:?}");
    assert!(before.installed);
    let webview = p.program.with_file_name("EdgeWebView").join("Application");
    let had_webview = webview.is_dir();
    let left = edge::remove(&p, &mut WinRegistry, &WinShell, true).unwrap();
    println!("could not delete: {left:?}, webview2 there: {had_webview}");
    assert!(!p.browser().exists() && !p.program.exists() && !p.data.exists());
    assert!(p.shortcuts.iter().all(|s| !s.exists()));
    assert_eq!(webview.is_dir(), had_webview);
    assert!(p.program.with_file_name("EdgeUpdate").is_dir());
    assert!(WinRegistry.read(Hive::Hklm, "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdateDev", "AllowUninstall").unwrap().is_none());
    edge::allow_again(&mut WinRegistry).unwrap();
}

#[cfg(windows)]
/// Draws `n` empty pictures in a small window with Windows' software renderer, `ms` apart.
fn draw_frames(n: u32, ms: u64) {
    use windows::core::w;
    use windows::Win32::Foundation::{HMODULE, TRUE};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    use windows::Win32::Graphics::Direct3D11::{D3D11CreateDeviceAndSwapChain, D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION};
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_EFFECT_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT};
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP, WS_VISIBLE};
    // SAFETY: only valid handles from the calls before are used, and the window is destroyed last.
    unsafe {
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("frames"), WS_POPUP | WS_VISIBLE, 0, 0, 200, 200, None, None, None, None).unwrap();
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC { Width: 200, Height: 200, Format: DXGI_FORMAT_R8G8B8A8_UNORM, ..Default::default() },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 1,
            OutputWindow: window,
            Windowed: TRUE,
            SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
            Flags: 0,
        };
        let mut chain = None;
        D3D11CreateDeviceAndSwapChain(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&desc), Some(&mut chain), None, None, None).unwrap();
        let chain = chain.unwrap();
        for _ in 0..n {
            let _ = chain.Present(0, DXGI_PRESENT(0));
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        drop(chain);
        let _ = DestroyWindow(window);
    }
}

#[cfg(windows)]
#[test]
fn frames_are_counted_right() {
    use astral_core::fps;
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let artist = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(1));
        let t = Instant::now();
        draw_frames(400, 15);
        400.0 / t.elapsed().as_secs_f64()
    });
    let frames = fps::measure(|| start.elapsed() < Duration::from_secs(12)).unwrap();
    let real = artist.join().unwrap();
    println!("{:?}", frames.iter().map(|(k, v)| (k, v.len())).collect::<Vec<_>>());
    let me = std::process::id();
    let (name, s, _) = fps::pick(&frames, &|p| (p == me).then(|| "test.exe".into())).expect("our own frames are seen");
    println!("{name}: drew {real:.1} FPS, measured {:.1}, 1% low {:.1}, 0.1% low {:.1}, {} frames", s.average, s.low1, s.low01, s.frames);
    assert!((395..=400).contains(&s.frames), "{}", s.frames);
    assert!((s.average / real - 1.0).abs() < 0.05);
}

/// Slow frames in a real window are found, and the clock of the readings fits the clock of the frames.
#[test]
fn slow_frames_are_found_and_explained() {
    use astral_core::{fps, stutter};
    use std::time::{Duration, Instant, SystemTime};
    let clock = || SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos() as i64 / 100 + 116_444_736_000_000_000;
    let start = Instant::now();
    let artist = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(1));
        for part in 0..4 {
            draw_frames(120, 15);
            // Between two parts the window stands still for a moment.
            println!("part {part} drawn");
        }
    });
    let moments = std::sync::Mutex::new(Vec::new());
    let mut last = Instant::now();
    let frames = fps::measure(|| {
        if last.elapsed() > Duration::from_secs(1) {
            last = Instant::now();
            moments.lock().unwrap().push(stutter::Moment { clock: clock(), cpu: 50.0, free: 0.5, ..Default::default() });
        }
        start.elapsed() < Duration::from_secs(14)
    }).unwrap();
    artist.join().unwrap();
    let me = std::process::id();
    let mut t: Vec<i64> = frames.iter().filter(|(k, _)| k.0 == me).flat_map(|(_, v)| v.clone()).collect();
    t.sort_unstable();
    let r = stutter::explain(&t, moments.into_inner().unwrap());
    println!("usual {:.1} ms, hitches {:?}, level {}, {} readings, {:?}", r.usual_ms, r.hitches, r.level, r.moments.len(), r.causes);
    assert!((14.0..=17.5).contains(&r.usual_ms));
    assert!(r.moments.len() >= 5 && r.moments.iter().all(|m| m.at > 0.0 && m.at < 15.0), "the clocks do not fit: {:?}", r.moments);
}

#[test]
fn drivers_are_timed() {
    use astral_core::latency;
    use std::time::{Duration, Instant};
    let modules = latency::modules();
    println!("{} drivers in memory, such as {:?}", modules.len(), modules.iter().take(3).collect::<Vec<_>>());
    assert!(modules.len() > 50);
    for round in 0..2 {
        let start = Instant::now();
        // The second time with something to do: real traffic must show in the network's part.
        let busy = (round == 1).then(|| std::thread::spawn(|| astral_core::lag::stage("down", 4, &|| true).map(|s| s.mbps)));
        let truth = std::thread::spawn(|| ps("$c=(Get-Counter '\\Processor(_Total)\\DPCs Queued/sec','\\Processor(_Total)\\Interrupts/sec' -SampleInterval 4 -MaxSamples 1).CounterSamples; $c | ForEach-Object { $_.Path.Split('\\')[-1] + ' ' + [int]$_.CookedValue }"));
        *latency::COUNTS.lock().unwrap() = [0; 260];
        let r = latency::measure(|| start.elapsed() < Duration::from_secs(6)).unwrap();
        println!("Windows' own counters: {}", truth.join().unwrap().replace(['\r', '\n'], " "));
        println!("by number (256 other, 257 negative, 258 too long, 259 lost): {:?}, belong to nobody {} of {}", latency::COUNTS.lock().unwrap().iter().enumerate().filter(|c| *c.1 > 0).collect::<Vec<_>>(), r.nobody, r.events);
        println!("round {round}, {:.1} s, {:.0} events a second, traffic {:?}", r.seconds, r.drivers.iter().map(|d| d.per_second).sum::<f64>(), busy.map(|b| b.join().unwrap()));
        for d in &r.drivers {
            println!("  {:<22} {:<40} worst {:>8.1} us, mean {:>6.1}, {:>7.1}/s, long {}, {}", d.file, d.what, d.worst_us, d.average_us, d.per_second, d.long, d.level);
        }
        assert!(r.drivers.iter().any(|d| d.file.eq_ignore_ascii_case("ntoskrnl.exe") || d.file.to_lowercase().ends_with(".sys")));
        assert!(r.drivers.iter().all(|d| d.average_us <= d.worst_us && d.average_us < 20_000.0));
    }
}

#[test]
fn the_ping_is_measured_with_a_full_line() {
    use astral_core::lag;
    println!("router {:?}", lag::router());
    println!("ping to this PC {:?}", lag::ping(std::net::Ipv4Addr::LOCALHOST, 500));
    assert!(lag::ping(std::net::Ipv4Addr::LOCALHOST, 500).is_some());
    for part in ["idle", "down", "up"] {
        let s = lag::stage(part, 4, &|| true);
        println!("{part}: {s:?}");
        // Whether a server for uploads answers is not up to us.
        assert!(s.is_ok() || part == "up" && s == Err(lag::NO_SERVER.to_string()));
    }
}

#[test]
fn the_parts_of_this_pc_and_their_drivers_are_read() {
    use astral_core::{drivers, programs};
    let list: Vec<(String, String)> = programs::scan(&WinRegistry, &real_env).unwrap().into_iter().map(|p| (p.name, p.version)).collect();
    let pc = drivers::read_pc(&WinShell, &list).unwrap();
    println!("{pc:#?}");
    assert!(!pc.cpu.is_empty() && pc.build > 17000);
    println!("{:#?}", drivers::look(&drivers::Internet, &pc));
}

#[test]
fn the_bios_and_the_programs_in_the_way_are_read() {
    use astral_core::{bios, hogs, programs, sensors};
    let raw = bios::read(&WinShell).unwrap();
    println!("{raw:#?}");
    assert!(!raw.cpu_id.is_empty() && raw.date.len() == 10);
    println!("{:#?}", bios::guide(&raw, &sensors::read_hardware_info(&WinShell).unwrap(), &log::today()));
    let names: Vec<String> = programs::scan(&WinRegistry, &real_env).unwrap().into_iter().map(|p| p.name).collect();
    println!("{:#?}", hogs::find(&["explorer.exe".into()], &names));
    println!("PC stops {:?}", astral_core::crashes::hard_stops(&WinShell).unwrap());
}

#[test]
fn game_servers_answer() {
    let f = astral_core::servers::look(&astral_core::drivers::Internet).unwrap();
    println!("note {:?}", f.note);
    for p in f.cs2.iter().chain(&f.cities) {
        println!("{:<40} {:>7.1} ms, lost {} of {}", p.name, p.ping.usual_ms, p.ping.lost, p.ping.sent);
    }
    assert!(f.cities.len() >= 12 && f.cities.windows(2).all(|w| w[0].ping.usual_ms <= w[1].ping.usual_ms));
}

#[test]
fn without_an_nvidia_card_no_clocks_are_offered() {
    use astral_core::gpu_clock::{attempt, load, Boost, Clocks, Driver};
    let f = journal("clock");
    assert!(Clocks.cards().is_empty());
    assert!(attempt(&Clocks, &f, 0, Boost { core: 50, memory: 0 }, 1).is_err() && load(&f).is_none());
}

/// The interrupt tweaks reach real cards, and undo leaves nothing behind.
#[test]
fn pci_cards_are_found_and_put_back() {
    let (mut e, j) = (engine("pci"), journal("pci"));
    let cat = Catalogue::embedded().unwrap();
    let Action::Registry(ops) = &cat.find("exp-interrupt-priority").unwrap().action else { panic!() };
    let real = astral_core::tweaks::on_this_pc(&WinRegistry, ops);
    println!("{} cards: {:?}", real.len(), real.iter().map(|o| &o.key).collect::<Vec<_>>());
    if real.is_empty() { return }
    let read = || real.iter().map(|o| WinRegistry.read(o.hive, &o.key, &o.name).unwrap()).collect::<Vec<_>>();
    let before = read();
    e.set("exp-interrupt-priority", true).unwrap();
    assert!(read().iter().all(|v| *v == Some(RawVal::Dword(3))));
    e.set("exp-interrupt-priority", false).unwrap();
    assert_eq!(read(), before);
    let _ = std::fs::remove_file(j);
}

/// What people do: an old Opera GX is found and updated.
#[cfg(windows)]
#[test]
fn every_program_can_be_updated_like_opera_gx() {
    use astral_core::{job, winget};
    if real_env("ASTRAL_APPS").is_none_or(|v| !v.starts_with("0/")) { return }
    let tool = winget::find().unwrap();
    let mut args = winget::install_args("Opera.OperaGX");
    args.extend(["--version", "141.0.6089.56"]);
    println!("old one: {:?}", job::run(&tool, &args).unwrap().0);
    let newer = winget::upgrades().unwrap();
    println!("newer: {newer:?}");
    assert!(newer.iter().any(|n| n.id == "Opera.OperaGX"));
    println!("update: {:?}", winget::each(&[("Opera.OperaGX".into(), "Opera GX".into())], true).unwrap());
    assert!(winget::upgrades().unwrap().iter().all(|n| n.id != "Opera.OperaGX"));
}

/// Installs the programs in the list for real, a part on each machine: ASTRAL_APPS is "0/6", "1/6" and so on.
#[cfg(windows)]
#[test]
fn every_program_in_the_list_installs() {
    use astral_core::{job, programs, winget};
    let Some((part, of)) = real_env("ASTRAL_APPS").and_then(|v| v.split_once('/').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()))) else { return };
    let only = real_env("ASTRAL_APPS_ONLY").unwrap_or_default();
    let reg = WinRegistry;
    let names = || programs::scan(&reg, &real_env).unwrap().into_iter().map(|p| p.name).collect::<Vec<_>>();
    let (mut bad, mut unseen) = (Vec::new(), Vec::new());
    for p in winget::packages().iter().enumerate().filter(|(n, p)| if only.is_empty() { n % of == part } else { only.split(',').any(|o| o == p.id) }).map(|(_, p)| p) {
        if p.window { println!("{}: needs somebody to click", p.id); continue }
        let before = names();
        if winget::mark(&before).iter().any(|q| q.id == p.id && q.installed) {
            println!("{}: on the machine already", p.id);
            continue;
        }
        let (items, clock) = (vec![(p.id.clone(), p.title.clone())], std::time::Instant::now());
        job::begin("Install", true, move || winget::each(&items, false)).unwrap();
        let s = loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let s = job::status().unwrap();
            if !s.running { break s }
            if clock.elapsed().as_secs() > 480 { job::stop() }
        };
        let after = names();
        let added: Vec<_> = after.iter().filter(|n| !before.contains(n)).collect();
        println!("\n{}: {:?} {:?} after {} s, Windows lists {added:?}", p.id, s.done, s.error, clock.elapsed().as_secs());
        if s.error.is_some() { bad.push(p.id.clone()) }
        else if !winget::mark(&after).iter().any(|q| q.id == p.id && q.installed) {
            let known = winget::list(&after).unwrap().iter().any(|q| q.id == p.id && q.installed);
            unseen.push(format!("{} (winget knows: {known})", p.id));
        }
    }
    println!("FAILED: {bad:?}\nNOT RECOGNISED BY NAME: {unseen:?}");
}

#[cfg(windows)]
#[test]
fn programs_are_installed_with_winget() {
    use astral_core::winget;
    let tool = winget::find().unwrap();
    println!("winget: {}", tool.display());
    println!("updates: {:?}", winget::upgrades().unwrap());
    // Every program in the list must exist under that name.
    let missing: Vec<_> = winget::packages().iter().filter(|p| astral_core::job::run(&tool, &["show", "--id", &p.id, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"]).map(|r| r.0) != Ok(0)).map(|p| &p.id).collect();
    assert!(missing.is_empty(), "not in winget: {missing:?}");
    let r = winget::each(&[("voidtools.Everything".into(), "Everything".into())], false);
    println!("install: {r:?}");
    assert!(r.is_ok());
    let have: Vec<_> = winget::list(&[]).unwrap().into_iter().filter(|p| p.installed).map(|p| p.id).collect();
    println!("installed: {have:?}");
    assert!(have.iter().any(|i| i == "voidtools.Everything"));
}

#[cfg(windows)]
#[test]
fn windows_features_can_be_changed_and_put_back() {
    use astral_core::{features, job, real::WinShell};
    let list = features::list(&WinShell).unwrap();
    println!("features: {:?}", list.iter().map(|f| (&f.id, f.on)).collect::<Vec<_>>());
    assert!(list.len() > 3);
    let file = std::env::temp_dir().join("astral-features-real.json");
    let _ = std::fs::remove_file(&file);
    let dism = native::system_program("dism").unwrap();
    let mut run = |a: &[&str]| job::run(&dism, a).map(|r| r.0);
    let id = "TelnetClient";
    let was = list.iter().find(|f| f.id == id).unwrap().on;
    features::set(&file, &list, id, !was, &mut run).unwrap();
    let now = features::list(&WinShell).unwrap();
    assert_eq!(now.iter().find(|f| f.id == id).unwrap().on, !was);
    assert_eq!(features::load(&file).get(id), Some(&was));
    features::set(&file, &now, id, was, &mut run).unwrap();
    assert_eq!(features::list(&WinShell).unwrap().iter().find(|f| f.id == id).unwrap().on, was);
    assert!(features::load(&file).is_empty());
}

/// Only on a machine that is thrown away afterwards.
#[cfg(windows)]
#[test]
fn windows_update_and_onedrive_for_real() {
    use astral_core::real::{WinRegistry, WinShell};
    use astral_core::{onedrive, overlays, restore};
    if std::env::var("ASTRAL_REMOVE_EDGE").as_deref() != Ok("1") {
        return println!("skipped");
    }
    let var = |n: &str| std::env::var(n).ok();
    println!("vulkan layers: {:?}", overlays::vulkan_layers(&WinRegistry));
    println!("install onedrive: {:?}", astral_core::winget::each(&[("Microsoft.OneDrive".into(), "OneDrive".into())], false));
    let s = onedrive::status(&WinRegistry, &var);
    println!("onedrive: {s:?}");
    if s.installed {
        println!("left: {:?}", onedrive::remove(&mut WinRegistry, &WinShell, &var).unwrap());
        assert!(!onedrive::status(&WinRegistry, &var).installed);
    }
    let r = restore::windows_update(&WinShell);
    println!("update: {r:?}");
    assert!(r.is_ok());
    // As the signed-in person, through the desktop.
    let file = std::env::temp_dir().join("astral-as-user.txt");
    let _ = std::fs::remove_file(&file);
    let script = astral_core::programs::as_user_script(&native::system_program("cmd").unwrap().display().to_string(), &format!("/c whoami /groups > \"{}\"", file.display()));
    use astral_core::Shell;
    let out = WinShell.run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script]).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(4));
    println!("as user: started {}, wrote {}, {}", out.ok, file.exists(), out.stderr.lines().next().unwrap_or(""));
}

/// 10 to 30 minutes, so only when asked for.
#[cfg(windows)]
#[test]
fn windows_files_are_repaired() {
    if std::env::var("ASTRAL_REPAIR").as_deref() != Ok("1") {
        return println!("skipped, ASTRAL_REPAIR is not 1");
    }
    let r = astral_core::restore::windows_files();
    println!("repair: {r:?}");
    assert!(r.is_ok());
}

#[cfg(windows)]
#[test]
fn a_background_program_gives_way_and_comes_back() {
    use std::os::windows::process::CommandExt;
    // Normal priority on purpose: a program inherits a lower one from who starts it.
    let mut p = std::process::Command::new(native::system_program("ping").unwrap()).creation_flags(0x20).args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    assert!(native::give_way(p.id(), true) && !native::give_way(p.id(), true), "changed once");
    assert!(native::give_way(p.id(), false) && !native::give_way(p.id(), false));
    let _ = p.kill();
    let _ = p.wait();
}

/// How much work a game-like program gets done while others keep every core busy, before and after they give way.
#[cfg(windows)]
#[test]
fn giving_way_gives_the_game_more_processor() {
    use std::os::windows::process::CommandExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};
    let cores = std::thread::available_parallelism().unwrap().get();
    let work = || {
        let sum = AtomicU64::new(0);
        std::thread::scope(|s| {
            for _ in 0..cores {
                s.spawn(|| {
                    let (t, mut n, mut x) = (Instant::now(), 0u64, 1u64);
                    while t.elapsed() < Duration::from_secs(4) {
                        for _ in 0..10_000 {
                            x = std::hint::black_box(x.wrapping_mul(6364136223846793005).wrapping_add(1));
                        }
                        n += 1;
                    }
                    sum.fetch_add(n, Ordering::Relaxed);
                });
            }
        });
        sum.into_inner() as f64
    };
    // CI starts this test below normal priority. A game runs at normal.
    native::give_way(std::process::id(), false);
    let alone = work();
    let shell = native::system_program("powershell").unwrap();
    let mut others: Vec<_> = (0..cores).map(|_| std::process::Command::new(&shell).args(["-NoProfile", "-Command", "while($true){}"]).creation_flags(0x0800_0020).spawn().unwrap()).collect();
    std::thread::sleep(Duration::from_secs(5));
    let before = work();
    let changed = others.iter().filter(|o| native::give_way(o.id(), true)).count();
    let after = work();
    for o in &mut others {
        let _ = o.kill();
        let _ = o.wait();
    }
    println!("{cores} cores, {changed} programs give way. Work compared with nothing else running: {:.0}% before, {:.0}% after", before / alone * 100.0, after / alone * 100.0);
    assert_eq!(changed, cores);
    assert!(after > before);
}

/// NVIDIA's tool never answers when the driver has crashed. Astral must not wait for ever.
#[cfg(windows)]
#[test]
fn a_program_that_never_answers_is_given_up() {
    use astral_core::Shell;
    let t = std::time::Instant::now();
    let e = WinShell.run_within("powershell", &["-NoProfile", "-Command", "Start-Sleep 60"], 3).unwrap_err();
    assert!(e.contains("3 seconds") && t.elapsed().as_secs() < 10, "{e} {:?}", t.elapsed());
    // A long answer still comes whole.
    let o = WinShell.run_within("powershell", &["-NoProfile", "-Command", "'x' * 300000; [Console]::Error.Write('y' * 100000); exit 3"], 60).unwrap();
    assert!(!o.ok && o.stdout.trim().len() == 300_000 && o.stderr.len() >= 100_000, "{} {}", o.stdout.len(), o.stderr.len());
}

/// The graphics driver stopping is written in Windows' own log. The test machine has no card, so the line is written here.
#[cfg(windows)]
#[test]
fn a_graphics_driver_crash_is_found() {
    let sh = LoggedShell(WinShell);
    let before = astral_core::crashes::graphics(&sh).unwrap().len();
    println!("{}", ps("if(-not [Diagnostics.EventLog]::SourceExists('Display')){ New-EventLog -LogName System -Source Display }; Write-EventLog -LogName System -Source Display -EventId 4101 -EntryType Warning -Message 'Display driver test stopped responding and has successfully recovered.'"));
    let found = astral_core::crashes::graphics(&sh).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    assert!(found.len() > before && now.abs_diff(*found.last().unwrap()) < 120_000, "{found:?}");
}

/// Memory a background program holds but does not use, and the files Windows keeps in memory.
#[cfg(windows)]
#[test]
fn unused_memory_can_be_taken_back() {
    use std::os::windows::process::CommandExt;
    let shell = native::system_program("powershell").unwrap();
    let ask = |script: &str| -> f64 {
        let o = std::process::Command::new(&shell).args(["-NoProfile", "-Command", script]).creation_flags(0x0800_0000).output().unwrap();
        String::from_utf8_lossy(&o.stdout).trim().parse().unwrap()
    };
    let mut hog = std::process::Command::new(&shell).args(["-NoProfile", "-Command", "$a = New-Object byte[] 400MB; for($i=0;$i -lt $a.Length;$i+=4096){$a[$i]=1}; Start-Sleep 120"]).creation_flags(0x0800_0000).spawn().unwrap();
    let held = format!("[int]((Get-Process -Id {}).WorkingSet64 / 1MB)", hog.id());
    let mut before = 0.0;
    for _ in 0..40 {
        before = ask(&held);
        if before > 400.0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let done = native::trim(hog.id());
    let after = ask(&held);
    let _ = hog.kill();
    let _ = hog.wait();
    println!("background program: {before} MB -> {after} MB");
    assert!(done && before > 400.0 && after < before / 4.0, "{before} -> {after}");
    let files = "$m = Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory; [int](($m.StandbyCacheNormalPriorityBytes + $m.StandbyCacheReserveBytes + $m.StandbyCacheCoreBytes) / 1MB)";
    let had = ask(files);
    assert!(native::drop_file_cache());
    println!("files kept in memory: {had} MB -> {} MB", ask(files));
}

#[cfg(windows)]
#[test]
fn a_program_can_be_given_its_own_cores() {
    use astral_core::cores;
    let all = cores::cpus();
    println!("{all:?}");
    assert_eq!(all.len(), std::thread::available_parallelism().unwrap().get());
    assert_eq!(all.iter().filter(|c| c.index == 0).count(), 1);
    let mut want: Vec<u32> = all.iter().filter(|c| c.index > 1).map(|c| c.id).collect();
    want.sort_unstable();
    let mut p = std::process::Command::new(native::system_program("ping").unwrap()).args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    assert!(cores::given(p.id()).unwrap().is_empty());
    assert!(cores::give(p.id(), &want));
    let mut got = cores::given(p.id()).unwrap();
    got.sort_unstable();
    assert_eq!(got, want);
    assert!(cores::give(p.id(), &[]));
    assert!(cores::given(p.id()).unwrap().is_empty());
    let _ = p.kill();
    let _ = p.wait();
}

/// The way it works for games nobody may open: what the launcher is allowed is handed down to what it starts.
#[cfg(windows)]
#[test]
fn a_launcher_hands_its_cores_down_to_the_game() {
    use astral_core::cores;
    use std::os::windows::process::CommandExt;
    let cmd = native::system_program("cmd").unwrap();
    // Waits a little and then starts ping, as a launcher starts a game.
    let mut launcher = std::process::Command::new(&cmd).args(["/c", "ping -n 4 127.0.0.1 >nul & ping -n 21 127.0.0.2 >nul"]).creation_flags(0x0800_0000).spawn().unwrap();
    let all = cores::allowed(launcher.id()).unwrap();
    let want = all & !0b11;
    assert!(cores::allow(launcher.id(), want));
    assert_eq!(cores::allowed(launcher.id()), Some(want));
    std::thread::sleep(std::time::Duration::from_secs(8));
    let out = std::process::Command::new(native::system_program("powershell").unwrap()).args(["-NoProfile", "-Command", &format!("(Get-CimInstance Win32_Process -Filter 'ParentProcessId={}' | Where-Object Name -eq 'PING.EXE').ProcessId", launcher.id())]).output().unwrap();
    let game: u32 = String::from_utf8_lossy(&out.stdout).trim().parse().expect("the game runs");
    println!("launcher and game may use {want:#b} of {all:#b}");
    assert_eq!(cores::allowed(game), Some(want));
    assert!(cores::allow(launcher.id(), 0));
    assert_eq!(cores::allowed(launcher.id()), Some(all));
    let _ = launcher.kill();
    let _ = launcher.wait();
}

/// Stands for a game in the test below: works for four seconds on every core and says how much it got done.
#[cfg(windows)]
#[test]
#[ignore = "started by another test"]
fn game_like_work() {
    use std::time::{Duration, Instant};
    let cores = std::thread::available_parallelism().unwrap().get();
    let threads: Vec<_> = (0..cores)
        .map(|_| {
            std::thread::spawn(|| {
                let (t, mut n, mut x) = (Instant::now(), 0u64, 1u64);
                while t.elapsed() < Duration::from_secs(4) {
                    for _ in 0..10_000 {
                        x = std::hint::black_box(x.wrapping_mul(6364136223846793005).wrapping_add(1));
                    }
                    n += 1;
                }
                n
            })
        })
        .collect();
    println!("WORK {} END", threads.into_iter().map(|t| t.join().unwrap()).sum::<u64>());
}

/// The registry value alone, read by Windows when the program starts.
#[cfg(windows)]
#[test]
fn the_priority_in_the_registry_gives_a_game_more_processor() {
    use std::os::windows::process::CommandExt;
    let game = std::env::temp_dir().join("astral-test-game.exe");
    std::fs::copy(std::env::current_exe().unwrap(), &game).unwrap();
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\astral-test-game.exe";
    let perf = format!(r"{key}\PerfOptions");
    let play = || -> f64 {
        let out = std::process::Command::new(&game).args(["--exact", "game_like_work", "--ignored", "--nocapture"]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.split("WORK ").nth(1).and_then(|t| t.split(' ').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{text}"))
    };
    // CI starts tests below normal, and a program inherits that.
    native::give_way(std::process::id(), false);
    let alone = play();
    let cores = std::thread::available_parallelism().unwrap().get();
    let shell = native::system_program("powershell").unwrap();
    let mut others: Vec<_> = (0..cores).map(|_| std::process::Command::new(&shell).args(["-NoProfile", "-Command", "while($true){}"]).creation_flags(0x0800_0020).spawn().unwrap()).collect();
    std::thread::sleep(std::time::Duration::from_secs(5));
    let normal = play();
    let with = |class: u32| {
        WinRegistry.write(Hive::Hklm, &perf, "CpuPriorityClass", &RawVal::Dword(class)).unwrap();
        play()
    };
    let (above, high) = (with(6), with(3));
    for o in &mut others {
        let _ = o.kill();
        let _ = o.wait();
    }
    let quiet = play();
    WinRegistry.delete_key(Hive::Hklm, &perf).unwrap();
    WinRegistry.delete_key(Hive::Hklm, key).unwrap();
    let _ = std::fs::remove_file(&game);
    println!("PRIORITY busy PC: normal {:.0}%, above normal {:.0}%, high {:.0}%. Quiet PC with high: {:.0}%", normal / alone * 100.0, above / alone * 100.0, high / alone * 100.0, quiet / alone * 100.0);
    assert!(high > normal);
}

/// Runs the menu entries' own commands on a file with a difficult name, and checks that undo leaves no empty entries.
#[test]
fn the_right_click_menu_entries_work_and_leave_nothing_behind() {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const MENU: &str = "Software\\Classes\\exefile\\shell\\AstralPriority";
    let mut eng = engine("menus");
    eng.set("priority-menu", true).unwrap();
    eng.set("explorer-restart-menu", true).unwrap();
    let dir = std::env::temp_dir().join("astral A & B (1)");
    std::fs::create_dir_all(&dir).unwrap();
    let app = dir.join("astral test.exe");
    // Waits for input in its own window, and starts from any folder.
    std::fs::copy("C:\\Windows\\System32\\cmd.exe", &app).unwrap();
    for (key, want) in [("1high", "High"), ("2above", "AboveNormal"), ("3normal", "Normal"), ("4below", "BelowNormal")] {
        let Ok(Some(RawVal::ExpandStr(line))) = WinRegistry.read(Hive::Hkcu, &format!("{MENU}\\shell\\{key}\\command"), "") else { panic!("{key} has no command") };
        // As Explorer does it: the program in the line, and the rest exactly as written.
        let line = line.replace("%SystemRoot%", "C:\\Windows").replace("%1", &app.display().to_string());
        let (exe, rest) = line.split_once(' ').unwrap();
        assert!(Command::new(exe).raw_arg(rest).status().unwrap().success(), "{line}");
        let ask = "$p = $null; foreach ($i in 1..40) { $p = Get-Process 'astral test' -ErrorAction SilentlyContinue; if ($p) { break }; Start-Sleep -Milliseconds 250 }; \"$($p.PriorityClass)\"; $p | Stop-Process -Force; $p | Wait-Process -Timeout 10";
        let out = Command::new("powershell").args(["-NoProfile", "-Command", ask]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), want);
    }
    eng.revert_all().unwrap();
    for (root, name) in [("Software\\Classes\\exefile\\shell", "AstralPriority"), ("Software\\Classes\\DesktopBackground\\Shell", "AstralRestartExplorer")] {
        assert!(!WinRegistry.list_subkeys(Hive::Hkcu, root).unwrap().iter().any(|k| k == name), "{name} is still there");
    }
    let _ = std::fs::remove_dir_all(dir);
}
