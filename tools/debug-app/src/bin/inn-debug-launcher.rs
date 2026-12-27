#![cfg_attr(windows, windows_subsystem = "windows")]
// B198. Start the selected embedded app, then immediately release the launcher.
use inn_debug_app::current_app;
use std::{
    env, io,
    process::{Command, ExitCode},
};

fn launch() -> io::Result<()> {
    let exe = env::current_exe()?;
    let app = current_app(exe.parent().unwrap())?;
    Command::new(app).args(env::args_os().skip(1)).spawn()?;
    Ok(())
}

#[cfg(windows)]
fn report(message: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, style: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let text = wide(message);
    let caption = wide("INN Debug");
    // Both NUL-terminated strings live until the modal dialog returns.
    unsafe {
        MessageBoxW(0, text.as_ptr(), caption.as_ptr(), 0x10);
    }
}

fn main() -> ExitCode {
    if let Err(error) = launch() {
        let message = format!("INN 디버그 앱을 열 수 없습니다.\n{error}\n\n프로젝트에서 npm run build:debug 명령을 다시 실행하세요.");
        #[cfg(windows)]
        report(&message);
        #[cfg(not(windows))]
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
