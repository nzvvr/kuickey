use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// A path is stored just once, with a flag distinguishing files from folders.
#[derive(Default)]
pub struct FileCatalog {
    pub entries: BTreeMap<PathBuf, bool>,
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
                && !catalog.entries.contains_key(root)
                && regular_path(root)
                && root.is_dir()
            {
                catalog.roots.push(root.clone());
                catalog.insert_tree(root);
            }
        }
        catalog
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
            self.entries.insert(path, directory);
        }
    }

    /// Reconcile the affected subtree with disk, including both sides of renames.
    pub fn refresh(&mut self, path: &Path) {
        let Some(root) = self.roots.iter().find(|r| path.starts_with(r)) else {
            return;
        };
        let directory = self.entries.remove(path).unwrap_or(false);
        if directory {
            self.entries.retain(|entry, _| !entry.starts_with(path));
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
        let root = std::env::temp_dir().join(format!("kuickey-catalog-{}", std::process::id()));
        let sub = root.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let file = sub.join("résumé.txt");
        fs::write(&file, "secret").unwrap();
        let mut catalog = FileCatalog::scan(&[sub.clone(), root.clone(), root.join("missing")]);
        assert_eq!(catalog.roots, vec![root.clone()]);
        assert_eq!(catalog.entries.get(&file), Some(&false));
        let renamed = sub.join("other");
        fs::rename(&file, &renamed).unwrap();
        catalog.refresh(&file);
        catalog.refresh(&renamed);
        assert!(!catalog.entries.contains_key(&file));
        assert!(catalog.entries.contains_key(&renamed));
        catalog.refresh(root.parent().unwrap());
        assert_eq!(catalog.entries.len(), 3);
        fs::remove_dir_all(&root).unwrap();
        catalog.refresh(&root);
        assert!(catalog.entries.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_expand_search_scope() {
        let base = std::env::temp_dir().join(format!("kuickey-links-{}", std::process::id()));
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
        assert_eq!(catalog.entries.len(), 1);
    }
}
