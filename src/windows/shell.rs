//! Windows Shell integration. All COM objects stay in the apartment that created them.
use gpui::RenderImage;
use shortcnt::{
    search::{Action, Applications, Target},
    settings::Language,
};
use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    sync::Arc,
};
use windows::{
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::*,
        System::{Com::*, Environment::ExpandEnvironmentStringsW},
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{GUID, HSTRING, Interface, PWSTR, w},
};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

pub struct Apartment;
impl Apartment {
    pub fn init() -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

unsafe fn owned_string(ptr: PWSTR) -> OsString {
    // Shell allocates these terminated strings with the COM task allocator.
    unsafe {
        let result = OsString::from_wide(ptr.as_wide());
        CoTaskMemFree(Some(ptr.as_ptr().cast()));
        result
    }
}

fn folder(id: &GUID) -> Option<PathBuf> {
    unsafe { Some(owned_string(SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?).into()) }
}

pub fn suggested() -> Vec<PathBuf> {
    [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads]
        .iter()
        .filter_map(folder)
        .collect()
}
pub fn start_menus() -> Vec<PathBuf> {
    [FOLDERID_Programs, FOLDERID_CommonPrograms]
        .iter()
        .filter_map(folder)
        .collect()
}

fn packaged_apps(apps: &mut Applications) -> windows::core::Result<()> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            items.Next(&mut next, None)?;
            let Some(item) = next[0].take() else { break };
            let Ok(id) = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else {
                continue;
            };
            let id = owned_string(id).to_string_lossy().into_owned();
            // AppsFolder also contains ordinary desktop apps from the Start menu.
            if !id.contains('!') {
                continue;
            }
            if let Ok(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY) {
                apps.0.push((
                    owned_string(name).to_string_lossy().into_owned(),
                    Target::Packaged(id),
                ));
            }
        }
    }
    Ok(())
}

fn link_identity(path: &Path) -> Option<String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(path.as_os_str()), STGM_READ)
            .ok()?;
        let mut dest = [0; 2048];
        let mut args = [0; 2048];
        link.GetPath(&mut dest, std::ptr::null_mut(), 0).ok()?;
        link.GetArguments(&mut args).ok()?;
        let to_string = |buf: &[u16]| {
            String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
        };
        let mut id = to_string(&dest).to_lowercase();
        if id.is_empty() {
            return None;
        }
        if args[0] != 0 {
            id.push('\0');
            id.push_str(&to_string(&args));
        }
        Some(id)
    }
}

fn app_path(value: &str) -> Option<PathBuf> {
    let value = value.trim().trim_matches('"');
    if !value.contains('%') {
        return Some(PathBuf::from(value));
    }
    let source = HSTRING::from(value);
    unsafe {
        let len = ExpandEnvironmentStringsW(&source, None);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0; len as usize];
        let written = ExpandEnvironmentStringsW(&source, Some(&mut buf));
        if written == 0 || written > len {
            return None;
        }
        Some(OsString::from_wide(&buf[..written as usize - 1]).into())
    }
}

pub fn applications() -> Applications {
    let mut apps = Applications::default();
    let mut directories = start_menus();
    let mut seen = HashSet::new();
    while let Some(root) = directories.pop() {
        let Ok(list) = fs::read_dir(root) else {
            continue;
        };
        for entry in list.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                directories.push(path);
                continue;
            }
            let Some(ext) = path.extension() else {
                continue;
            };
            let link = ext.eq_ignore_ascii_case("lnk");
            if !link && !ext.eq_ignore_ascii_case("exe") && !ext.eq_ignore_ascii_case("appref-ms") {
                continue;
            }
            let id = if link { link_identity(&path) } else { None }
                .unwrap_or_else(|| path.to_string_lossy().to_lowercase());
            if seen.insert(id)
                && let Some(title) = path.file_stem()
            {
                apps.0
                    .push((title.to_string_lossy().into_owned(), Target::Program(path)));
            }
        }
    }
    for hive in [CURRENT_USER, LOCAL_MACHINE] {
        for base in [
            r"Software\Microsoft\Windows\CurrentVersion\App Paths",
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths",
        ] {
            let Ok(key) = hive.open(base) else { continue };
            let Ok(names) = key.keys() else { continue };
            for name in names {
                let Ok(value) = key.open(&name).and_then(|k| k.get_string("")) else {
                    continue;
                };
                let Some(path) = app_path(&value) else {
                    continue;
                };
                if !path.is_absolute()
                    || !path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                    || !path.is_file()
                {
                    continue;
                }
                if seen.insert(path.to_string_lossy().to_lowercase())
                    && let Some(title) = path.file_stem()
                {
                    apps.0
                        .push((title.to_string_lossy().into_owned(), Target::Program(path)));
                }
            }
        }
    }
    let _ = packaged_apps(&mut apps);
    apps.0.sort_by_cached_key(|entry| entry.0.to_lowercase());
    apps
}

fn shell_name(target: &Target) -> Option<HSTRING> {
    if let Target::Packaged(id) = target {
        Some(format!(r"shell:AppsFolder\{id}").into())
    } else {
        target.path().map(|path| HSTRING::from(path.as_os_str()))
    }
}

// Called on a dedicated thread. Shell handlers can pump messages while
// handing a launch off to an existing process, including for .lnk files.
pub fn execute(target: &Target, action: Action) -> bool {
    let Ok(_com) = Apartment::init() else {
        return false;
    };
    let verb = match action {
        Action::Open => w!("open"),
        Action::Elevate => w!("runas"),
        Action::Reveal => return target.path().is_some_and(reveal),
        _ => return false,
    };
    if let Target::Packaged(id) = target {
        unsafe {
            let manager: windows::core::Result<IApplicationActivationManager> = CoCreateInstance(
                &ApplicationActivationManager,
                None,
                CLSCTX_LOCAL_SERVER | CLSCTX_INPROC_SERVER,
            );
            if let Ok(manager) = manager
                && manager
                    .ActivateApplication(&HSTRING::from(id), None, AO_NONE)
                    .is_ok()
            {
                return true;
            }
        }
    }
    let Some(name) = shell_name(target) else {
        return false;
    };
    // This thread has no message loop. Finish the shell handoff before it
    // exits, without waiting for the target app to exit or requiring a PID.
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb,
        lpFile: windows::core::PCWSTR(name.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut request).is_ok() }
}

fn reveal(path: &Path) -> bool {
    unsafe {
        let mut item = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(path.as_os_str()), None, &mut item, 0, None).is_err() {
            return false;
        }
        let result = SHOpenFolderAndSelectItems(item, None, 0);
        CoTaskMemFree(Some(item.cast()));
        result.is_ok()
    }
}

fn installation() -> Option<windows_registry::Key> {
    let key = CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Shortcnt")
        .ok()?;
    // Portable copies share the profile but don't inherit setup defaults.
    let installed = PathBuf::from(key.get_string("InstallLocation").ok()?).join("shortcnt.exe");
    let current = std::env::current_exe().ok()?;
    if !current
        .as_os_str()
        .eq_ignore_ascii_case(installed.as_os_str())
    {
        return None;
    }
    Some(key)
}

pub fn installed_launcher() -> bool {
    installation().is_some()
}

pub fn installer_language() -> Option<Language> {
    let key = installation()?;
    // MUI stores the decimal IDs of the English and Spanish NSIS language files.
    match key.get_string("InstallerLanguage").ok()?.as_str() {
        "1033" => Some(Language::En),
        "1034" => Some(Language::Es),
        _ => None,
    }
}

pub fn set_startup(enabled: bool) -> Result<(), String> {
    let key = CURRENT_USER
        .create(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|e| e.to_string())?;
    if enabled {
        let path = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_string("Shortcnt", format!("\"{}\" --background", path.display()))
            .map_err(|e| e.to_string())?;
        // A portable upgrade may still have the previous launcher's login command.
        if key.get_string("Kuickey").is_ok_and(|cmd| {
            cmd.starts_with('"')
                && cmd
                    .to_ascii_lowercase()
                    .ends_with(r#"\kuickey.exe" --background"#)
        }) {
            key.remove_value("Kuickey").map_err(|e| e.to_string())?;
        }
    } else if key.get_string("Shortcnt").is_ok() {
        key.remove_value("Shortcnt").map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn icon(target: &Target) -> Option<Arc<RenderImage>> {
    let name = shell_name(target)?;
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&name, None).ok()?;
        let bitmap = factory
            .GetImage(SIZE { cx: 48, cy: 48 }, SIIGBF_ICONONLY)
            .ok()?;
        let image = read_bitmap(bitmap);
        let _ = DeleteObject(bitmap.into());
        image
    }
}

unsafe fn read_bitmap(bitmap: HBITMAP) -> Option<Arc<RenderImage>> {
    unsafe {
        let mut desc = BITMAP::default();
        if GetObjectW(
            bitmap.into(),
            size_of::<BITMAP>() as i32,
            Some((&mut desc as *mut BITMAP).cast()),
        ) == 0
        {
            return None;
        }
        let (w, h) = (desc.bmWidth, desc.bmHeight);
        if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // Both top-down 32-bit DIBs and GPUI's sprite atlas expect BGRA bytes.
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let n = GetDIBits(
            dc,
            bitmap,
            0,
            h as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        if n != h {
            return None;
        }
        let buffer = image::RgbaImage::from_raw(w as u32, h as u32, pixels)?;
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_recovers_from_a_missing_shortcut_and_opens_a_running_program() {
        use crate::launch::Launches;
        use std::{
            process::{Command, Stdio},
            sync::mpsc,
            time::Duration,
        };
        use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

        let _com = Apartment::init().unwrap();
        let dir = std::env::temp_dir().join(format!("shortcnt-launch-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("Test client.lnk");
        let target = Target::Program(path.clone());
        assert!(!execute(&target, Action::Open));

        // Keep one instance alive on a pipe. The shortcut starts the same
        // executable with its own arguments and immediately exits.
        let exe = folder(&FOLDERID_System).unwrap().join("cmd.exe");
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(exe.as_os_str())).unwrap();
            link.SetArguments(w!("/d /c exit 0")).unwrap();
            link.SetShowCmd(SW_HIDE).unwrap();
            let file: IPersistFile = link.cast().unwrap();
            file.Save(&HSTRING::from(path.as_os_str()), true).unwrap();
        }
        let mut running = Command::new(exe)
            .args(["/d", "/q"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let (tx, rx) = mpsc::channel();
        let launch = Launches::default()
            .begin(&target, Action::Open, "test")
            .unwrap();
        launch
            .dispatch(execute, move |_, ok| tx.send(ok).unwrap())
            .unwrap();
        let opened = rx.recv_timeout(Duration::from_secs(10));
        let still_running = running.try_wait().unwrap().is_none();
        // wait() closes the stdin pipe and allows the first cmd.exe to exit.
        running.wait().unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
        assert!(opened.unwrap());
        assert!(still_running);
    }

    #[test]
    fn shortcuts_deduplicate_against_the_executable_but_keep_arguments() {
        let _com = Apartment::init().unwrap();
        let path = std::env::temp_dir().join(format!("shortcnt-{}.lnk", std::process::id()));
        let exe = std::env::current_exe().unwrap();
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(exe.as_os_str())).unwrap();
            let file: IPersistFile = link.cast().unwrap();
            let save = || file.Save(&HSTRING::from(path.as_os_str()), true).unwrap();
            save();
            let simple = link_identity(&path).unwrap();
            assert_eq!(simple, exe.to_string_lossy().to_lowercase());
            link.SetArguments(w!("--test")).unwrap();
            save();
            assert_ne!(link_identity(&path).unwrap(), simple);
        }
        fs::remove_file(path).unwrap();
    }
}
