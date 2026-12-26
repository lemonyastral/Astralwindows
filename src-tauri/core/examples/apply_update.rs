//! CI only, never shipped: runs the last step of an update with a local installer.
//! usage: apply_update <installer> <sha256> <app>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let installer = astral_core::update::local(a[1].as_ref(), &a[2]).expect("installer");
    astral_core::update::start(&installer, a[3].as_ref()).expect("start");
    // Astral itself also stays a moment, so that the installer is running before the file is let go.
    std::thread::sleep(std::time::Duration::from_millis(1500));
}
