//! What a program without a console needs on Windows: somewhere to write, and a way to say what went wrong.
use std::ffi::c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn AttachConsole(process: u32) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
}

/// Write to the terminal the game was started from, if there was one, and show crashes in a window.
pub fn prepare() {
    // SAFETY: -1 means the parent's console. Failing only means that there is none.
    let console = unsafe { AttachConsole(u32::MAX) } != 0;
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        usual(p);
        if console || std::thread::current().name() != Some("main") {
            return;
        }
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(&format!("Warlords had to stop.\n\n{p}")), wide("Warlords"));
        // SAFETY: both texts end in a zero and live until the box is closed. 0x10 is the error icon.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) };
    }));
}
