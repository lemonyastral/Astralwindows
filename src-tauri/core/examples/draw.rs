//! Draws in a window for some seconds, so that the tests have a "game" to measure. Not a part of Astral.

#[cfg(windows)]
fn main() {
    draw(std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60));
}
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
/// Draws empty pictures in a small window with Windows' software renderer, and stands still for a moment every third second.
fn draw(seconds: u64) {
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
        let start = std::time::Instant::now();
        let mut next = 3000;
        while start.elapsed().as_secs() < seconds {
            let _ = chain.Present(0, DXGI_PRESENT(0));
            let late = start.elapsed().as_millis() >= next;
            next += if late { 3000 } else { 0 };
            std::thread::sleep(std::time::Duration::from_millis(if late { 120 } else { 14 }));
        }
        drop(chain);
        let _ = DestroyWindow(window);
    }
}
