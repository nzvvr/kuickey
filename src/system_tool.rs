use std::{path::PathBuf, process::Command};

// Resolve Windows' built-in curl and tar from System32, never the current
// project or a PATH shim. Only fixed arguments and app-owned paths are used.
pub fn system_tool(name: &str) -> std::io::Result<Command> {
    use std::os::windows::{ffi::OsStringExt, process::CommandExt};
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buf = [0u16; 1024];
    let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return Err(std::io::Error::last_os_error());
    }
    let dir = PathBuf::from(std::ffi::OsString::from_wide(&buf[..len]));
    let mut cmd = Command::new(dir.join(format!("{name}.exe")));
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    Ok(cmd)
}
