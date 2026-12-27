use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

pub(crate) struct Entry {
    pub directory: bool,
    // The same 128 bits used in preferences, calculated once per indexed path.
    pub id: [u8; 16],
}

/// Siblings share one parent path.
#[derive(Default)]
pub struct FileCatalog {
    pub(crate) folders: BTreeMap<PathBuf, BTreeMap<Box<OsStr>, Entry>>,
    roots: Vec<PathBuf>,
}

fn regular_path(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    // Do not cross symlinks, junctions or other redirecting reparse points.
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !meta.is_symlink()
}

impl FileCatalog {
    pub fn scan(roots: &[PathBuf]) -> Self {
        let mut catalog = Self::default();
        let mut roots = roots.to_vec();
        roots.sort();
        for root in &roots {
            if root.is_absolute()
                && !catalog.roots.iter().any(|other| root.starts_with(other))
                && regular_path(root)
                && root.is_dir()
            {
                catalog.roots.push(root.clone());
                catalog.insert_tree(root);
            }
        }
        catalog
    }

    pub fn insert(&mut self, path: &Path, directory: bool) {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return; // A volume root has no searchable name.
        };
        let entries = match self.folders.get_mut(parent) {
            Some(entries) => entries,
            None => self.folders.entry(parent.to_owned()).or_default(),
        };
        let hash = crate::settings::fingerprint_hash(&path.to_string_lossy());
        let id = hash.as_bytes()[..16].try_into().unwrap();
        entries.insert(name.into(), Entry { directory, id });
    }

    fn insert_tree(&mut self, path: &Path) {
        let mut stack = vec![path.to_owned()];
        while let Some(path) = stack.pop() {
            if !regular_path(&path) {
                continue;
            }
            let directory = path.is_dir();
            if directory && let Ok(entries) = fs::read_dir(&path) {
                stack.extend(entries.flatten().map(|entry| entry.path()));
            }
            self.insert(&path, directory);
        }
    }

    /// Reconcile the affected subtree with disk, including both sides of renames.
    pub fn refresh(&mut self, path: &Path) {
        let Some(root) = self.roots.iter().find(|r| path.starts_with(r)) else {
            return;
        };
        if path
            .components()
            .any(|part| part == std::path::Component::ParentDir)
        {
            return;
        }
        let mut directory = path == root;
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name())
            && let Some(entries) = self.folders.get_mut(parent)
        {
            directory |= entries.remove(name).is_some_and(|e| e.directory);
            if entries.is_empty() {
                self.folders.remove(parent);
            }
        }
        if directory || self.folders.contains_key(path) {
            self.folders.retain(|entry, _| !entry.starts_with(path));
        }
        if path
            .ancestors()
            .take_while(|p| p.starts_with(root))
            .all(regular_path)
        {
            self.insert_tree(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_without_escaping_selected_roots() {
        let root = std::env::temp_dir().join(format!("shortcnt-catalog-{}", std::process::id()));
        let sub = root.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let file = sub.join("résumé.txt");
        fs::write(&file, "secret").unwrap();
        let mut catalog = FileCatalog::scan(&[sub.clone(), root.clone(), root.join("missing")]);
        assert_eq!(catalog.roots, vec![root.clone()]);
        assert!(!catalog.folders[&sub][file.file_name().unwrap()].directory);
        let renamed = sub.join("other");
        fs::rename(&file, &renamed).unwrap();
        catalog.refresh(&file);
        catalog.refresh(&renamed);
        assert!(!catalog.folders[&sub].contains_key(file.file_name().unwrap()));
        assert!(catalog.folders[&sub].contains_key(renamed.file_name().unwrap()));
        catalog.refresh(root.parent().unwrap());
        assert_eq!(catalog.folders.len(), 3);
        fs::remove_dir_all(&root).unwrap();
        catalog.refresh(&root);
        assert!(catalog.folders.is_empty());
    }

    #[test]
    fn shared_parent_is_stored_once() {
        let mut files = FileCatalog::default();
        for i in 0..10_000 {
            files.insert(
                &Path::new("documents/project/reports").join(format!("{i}.pdf")),
                false,
            );
        }
        assert_eq!(files.folders.len(), 1);
        assert_eq!(files.folders.values().next().unwrap().len(), 10_000);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_expand_search_scope() {
        let base = std::env::temp_dir().join(format!("shortcnt-links-{}", std::process::id()));
        let folder = base.join("included");
        let private = base.join("excluded");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(&private).unwrap();
        fs::write(private.join("secret.txt"), "private").unwrap();
        let link = folder.join("redirect");
        std::os::unix::fs::symlink(&private, &link).unwrap();
        let mut catalog = FileCatalog::scan(&[folder]);
        catalog.refresh(&link.join("secret.txt"));
        fs::remove_dir_all(base).unwrap();
        assert_eq!(catalog.folders.len(), 1);
    }
}
