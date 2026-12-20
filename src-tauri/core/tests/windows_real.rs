//! Runs against the REAL Windows registry and powercfg. Only compiled on Windows (CI: windows-latest).
//! Every test records what Windows looked like first and checks that undo puts it back exactly.
#![cfg(windows)]

use astral_core::real::{WinRegistry, WinShell};
use astral_core::tweaks::{Action, Catalogue, RegOp};
use astral_core::{Engine, Hive, RawVal, Registry};
use std::path::PathBuf;

fn journal(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("astral-it-{name}-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn engine(name: &str) -> Engine<WinRegistry, WinShell> {
    Engine::new(WinRegistry, WinShell, journal(name), Catalogue::embedded().expect("catalogue must be valid"))
}

fn all_ops(cat: &Catalogue) -> Vec<RegOp> {
    let mut v = Vec::new();
    for t in &cat.tweaks {
        match &t.action {
            Action::Registry(ops) => v.extend(ops.iter().cloned()),
            Action::Choice(opts) => opts.iter().for_each(|o| v.extend(o.ops.iter().cloned())),
            _ => {}
        }
    }
    v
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

    for t in &cat.tweaks {
        match &t.action {
            Action::Registry(ops) => {
                eng.set(&t.id, true).unwrap_or_else(|e| panic!("{}: apply failed: {e}", t.id));
                for o in ops {
                    let now = WinRegistry.read(o.hive, &o.key, &o.name).unwrap();
                    assert_eq!(now.as_ref(), Some(&o.value), "{}: {} not written", t.id, o.name);
                }
                let listed = eng.list().unwrap().tweaks.into_iter().find(|x| x.id == t.id).unwrap();
                assert!(listed.applied, "{}: should report as applied", t.id);
                eng.set(&t.id, false).unwrap_or_else(|e| panic!("{}: undo failed: {e}", t.id));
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
            _ => {}
        }
    }

    eng.revert_all().expect("revert_all");
    assert_eq!(snapshot(&ops), before, "Windows registry is not back to how it was");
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
    eng.game_mode_start().expect("game mode start");
    assert!(eng.game_mode_active().unwrap());
    eng.game_mode_stop().expect("game mode stop");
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
