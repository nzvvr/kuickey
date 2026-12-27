//! Local result artwork. Only known names can select a file in the theme directory.
use gpui::{DevicePixels, RenderImage, SvgRenderer, SvgSize, size};
use shortcnt::search::{SearchResult, Target};
use std::{
    collections::HashMap,
    env, fs,
    path::PathBuf,
    sync::{Arc, Weak},
};

pub(super) struct Theme {
    directory: Option<PathBuf>,
    renderer: SvgRenderer,
    // The panel owns the images and bounds their lifetime, even for shared file types.
    images: HashMap<&'static str, Weak<RenderImage>>,
}

impl Theme {
    pub(super) fn new(renderer: SvgRenderer) -> Self {
        let directory = env::current_exe()
            .ok()
            .map(|exe| exe.with_file_name("papirus"))
            .filter(|dir| dir.is_dir());
        #[cfg(debug_assertions)]
        let directory = directory
            .or_else(|| Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/papirus")));
        Self {
            directory,
            renderer,
            images: HashMap::new(),
        }
    }

    pub(super) fn icon(&mut self, hit: &SearchResult) -> Option<Arc<RenderImage>> {
        let dir = self.directory.as_ref()?;
        let name = icon_name(hit)?;
        if let Some(image) = self.images.get(name).and_then(Weak::upgrade) {
            return Some(image);
        }
        let bytes = fs::read(dir.join(format!("{name}.svg"))).ok()?;
        let svg = self.renderer.parse_svg(&bytes).ok()?;
        // Render at 2x the logical size of the 26 px result slot.
        let dimensions = SvgSize::ExactSize(size(DevicePixels(52), DevicePixels(52)));
        let image = self.renderer.render_parsed(&svg, dimensions).ok()?;
        self.images.insert(name, Arc::downgrade(&image));
        Some(image)
    }
}

fn icon_name(hit: &SearchResult) -> Option<&'static str> {
    Some(match &hit.target {
        Target::Folder(_) => "folder",
        Target::Calculation(_) => return None,
        Target::File(path) => match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "pdf" => "application-pdf",
            "zip" | "rar" | "7z" | "tar" | "gz" => "application-zip",
            "doc" | "docx" => "application-msword",
            "xls" | "xlsx" => "application-vnd.ms-excel",
            "ppt" | "pptx" => "application-vnd.ms-powerpoint",
            "txt" | "log" => "text-plain",
            "md" | "markdown" => "text-markdown",
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" => "image-x-generic",
            "mp3" | "wav" | "flac" | "m4a" | "ogg" => "audio-x-generic",
            "mp4" | "mkv" | "webm" | "avi" | "mov" => "video-x-generic",
            "json" => "application-json",
            "html" | "htm" => "text-html",
            "py" => "text-x-python",
            "rs" => "text-x-rust",
            _ => return None,
        },
        // Use the display name for Store apps, whose package IDs differ from their titles.
        Target::Program(_) | Target::Packaged(_) => {
            match hit.title.trim().to_ascii_lowercase().as_str() {
                "whatsapp" | "whatsapp desktop" => "whatsapp",
                "visual studio code" | "vs code" | "code" => "visual-studio-code",
                "google chrome" | "chrome" => "google-chrome",
                "microsoft edge" | "msedge" => "microsoft-edge",
                "firefox" | "mozilla firefox" => "firefox",
                "brave" | "brave browser" => "brave",
                "telegram" | "telegram desktop" => "telegram",
                "discord" => "discord",
                "vlc" | "vlc media player" => "vlc",
                "spotify" | "spotify music" => "spotify",
                "slack" => "slack",
                "github desktop" | "githubdesktop" => "github-desktop",
                "notion" => "notion",
                "steam" => "steam",
                "obs" | "obs studio" | "obs64" => "obs",
                "teams" | "microsoft teams" | "ms-teams" => "teams",
                "zoom" | "zoom workplace" => "zoom-desktop",
                "word" | "microsoft word" | "winword" => "ms-word",
                "excel" | "microsoft excel" => "ms-excel",
                "powerpoint" | "microsoft powerpoint" | "powerpnt" => "ms-powerpoint",
                "outlook" | "microsoft outlook" => "ms-outlook",
                "onedrive" | "microsoft onedrive" => "ms-onedrive",
                "terminal" | "windows terminal" => "utilities-terminal",
                "calculator" | "calculadora" | "calc" => "accessories-calculator",
                "notepad" | "bloc de notas" => "notepad",
                _ => return None,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(title: &str, target: Target) -> SearchResult {
        SearchResult {
            title: title.into(),
            target,
            score: 0,
        }
    }

    #[test]
    fn distinguishes_store_apps_shortcuts_and_file_extensions() {
        let whatsapp = hit("WhatsApp", Target::Packaged("package!App".into()));
        let code = hit("Visual Studio Code", Target::Program("Code.lnk".into()));
        let pdf = hit("WhatsApp.PDF", Target::File("WhatsApp.PDF".into()));
        assert_eq!(icon_name(&whatsapp), Some("whatsapp"));
        assert_eq!(icon_name(&code), Some("visual-studio-code"));
        assert_eq!(icon_name(&pdf), Some("application-pdf"));
        assert_eq!(
            icon_name(&hit("Chrome", Target::Folder("Chrome".into()))),
            Some("folder")
        );
        assert!(icon_name(&hit("Chrome tools", Target::Program("Tools.exe".into()))).is_none());
        assert!(icon_name(&hit("Code", Target::File("Code.exe".into()))).is_none());
        assert!(icon_name(&hit("36", Target::Calculation("36".into()))).is_none());
    }

    #[test]
    fn shares_folder_images_and_allows_native_fallback_if_missing() {
        let mut theme = Theme::new(SvgRenderer::new(Arc::new(())));
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/papirus");
        let a = hit("A", Target::Folder("A".into()));
        let b = hit("B", Target::Folder("B".into()));
        theme.directory = Some(dir.join("missing"));
        assert!(theme.icon(&a).is_none());
        theme.directory = Some(dir);
        let icon = theme.icon(&a).unwrap();
        assert!(Arc::ptr_eq(&icon, &theme.icon(&b).unwrap()));
        drop(icon);
        assert!(theme.images["folder"].upgrade().is_none());
    }
}
