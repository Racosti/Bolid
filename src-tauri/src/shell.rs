//! Starting other programs the way Explorer does (so Windows shows its own
//! admin prompt when a program needs it), and a few Windows pages Bolid can open.

use crate::i18n::t;

/// Split a command line from the registry into the program and its arguments.
/// Handles `"C:\path with spaces\x.exe" /args`, `MsiExec.exe /X{...}` and the
/// common unquoted `C:\Program Files\x\unins000.exe /arg`.
pub fn split_command(cmd: &str) -> (String, String) {
    let cmd = cmd.trim();
    if let Some(rest) = cmd.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (rest[..end].to_string(), rest[end + 1..].trim().to_string());
        }
        return (rest.to_string(), String::new());
    }
    let lower = cmd.to_ascii_lowercase();
    if let Some(i) = lower.find(".exe") {
        let end = i + 4;
        if cmd[end..].is_empty() || cmd[end..].starts_with(' ') {
            return (cmd[..end].to_string(), cmd[end..].trim().to_string());
        }
    }
    match cmd.split_once(' ') {
        Some((exe, args)) => (exe.to_string(), args.trim().to_string()),
        None => (cmd.to_string(), String::new()),
    }
}

/// Windows pages and tools Bolid may open. Only these names are accepted
/// from the UI, never a free-form command.
pub fn page_target(page: &str) -> Option<(&'static str, &'static str)> {
    Some(match page {
        "storage_sense" => ("ms-settings:storagesense", ""),
        "apps" => ("ms-settings:appsfeatures", ""),
        "startup_apps" => ("ms-settings:startupapps", ""),
        "disk_cleanup" => ("cleanmgr.exe", ""),
        "task_manager" => ("taskmgr.exe", ""),
        "windows_update" => ("ms-settings:windowsupdate", ""),
        "bolid_releases" => ("https://github.com/Racosti/Bolid/releases/latest", ""),
        "recovery" => ("ms-settings:recovery", ""),
        "gaming_captures" => ("ms-settings:gaming-gamedvr", ""),
        // Official driver pages (they list older versions too), opened in the browser.
        "drivers_nvidia" => ("https://www.nvidia.com/en-us/drivers/", ""),
        "drivers_amd" => ("https://www.amd.com/en/support/download/drivers.html", ""),
        "drivers_intel" => ("https://www.intel.com/content/www/us/en/download-center/home.html", ""),
        _ => return None,
    })
}

#[cfg(windows)]
pub fn open(file: &str, args: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, f, a) = (wide("open"), wide(file), wide(args));
    // SAFETY: all strings are NUL-terminated UTF-16 that live until the call returns.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            f.as_ptr(),
            if args.is_empty() { std::ptr::null() } else { a.as_ptr() },
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value greater than 32 on success.
    if r as isize > 32 {
        Ok(())
    } else {
        Err(t(
            format!("Nie udało się uruchomić: {file} (kod {})", r as isize),
            format!("Could not start: {file} (code {})", r as isize),
        ))
    }
}

/// Start a program with administrator rights: Windows shows its usual prompt
/// (unless Bolid already runs as admin). Returns the process handle, or None
/// if the user said no. The window is hidden.
#[cfg(windows)]
pub fn run_elevated(file: &str, args: &str) -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    // SAFETY: simple query of the current token.
    let admin = unsafe { IsUserAnAdmin() } != 0;
    let (verb, f, a) = (wide(if admin { "open" } else { "runas" }), wide(file), wide(args));
    // SAFETY: zeroed struct with cbSize set; strings live until the call returns.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = f.as_ptr();
    info.lpParameters = a.as_ptr();
    info.nShow = SW_HIDE;
    // SAFETY: info is fully initialised above.
    if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() {
        return None;
    }
    Some(info.hProcess)
}

#[cfg(not(windows))]
pub fn open(_file: &str, _args: &str) -> Result<(), String> {
    Err(t("To działa tylko w Windows.", "This only works on Windows."))
}

#[cfg(test)]
mod tests {
    use super::split_command;

    fn s(a: &str, b: &str) -> (String, String) {
        (a.to_string(), b.to_string())
    }

    #[test]
    fn splits_registry_commands() {
        assert_eq!(split_command(r#""C:\Program Files\A B\un.exe" /S"#), s(r"C:\Program Files\A B\un.exe", "/S"));
        assert_eq!(split_command("MsiExec.exe /X{1234}"), s("MsiExec.exe", "/X{1234}"));
        assert_eq!(split_command(r"C:\Program Files\Foo\unins000.exe"), s(r"C:\Program Files\Foo\unins000.exe", ""));
        assert_eq!(split_command(r"C:\Program Files\Foo\unins000.exe /x y"), s(r"C:\Program Files\Foo\unins000.exe", "/x y"));
        assert_eq!(split_command(r#""C:\x\Update.exe" --uninstall -s"#), s(r"C:\x\Update.exe", "--uninstall -s"));
        assert_eq!(split_command("rundll32 dfshim.dll,ShArpMaintain app"), s("rundll32", "dfshim.dll,ShArpMaintain app"));
    }
}
