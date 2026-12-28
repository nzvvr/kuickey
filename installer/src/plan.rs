use semver::Version;
use std::cmp::Ordering;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Plan {
    Install,
    Update,
    Reinstall,
    NewerInstalled,
    UnknownVersion,
}

impl Plan {
    pub fn detect(installed: &str, target: &str) -> Self {
        let Ok(target) = Version::parse(target) else {
            return Self::UnknownVersion;
        };
        if installed.is_empty() {
            return Self::Install;
        }
        let Ok(current) = Version::parse(installed) else {
            return Self::UnknownVersion;
        };
        match current.cmp_precedence(&target) {
            Ordering::Less => Self::Update,
            Ordering::Equal => Self::Reinstall,
            Ordering::Greater => Self::NewerInstalled,
        }
    }

    pub fn allowed(self) -> bool {
        matches!(self, Self::Install | Self::Update | Self::Reinstall)
    }

    pub fn version_label(self, installed: &str, target: &str) -> String {
        match self {
            Self::Update => format!("v{installed} → v{target}"),
            Self::NewerInstalled => format!("v{installed} > v{target}"),
            _ => format!("v{target}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_install_update_and_reinstall() {
        let target = "0.1.0-alpha.10";
        assert_eq!(Plan::detect("", target), Plan::Install);
        let update = Plan::detect("0.1.0-alpha.9", target);
        assert_eq!(update, Plan::Update);
        assert_eq!(
            update.version_label("0.1.0-alpha.9", target),
            "v0.1.0-alpha.9 → v0.1.0-alpha.10"
        );
        assert_eq!(Plan::detect(target, target), Plan::Reinstall);
        assert_eq!(Plan::detect("1.0.0+local", "1.0.0"), Plan::Reinstall);
        assert!(Plan::detect("0.1.0-rc.5", "0.1.0").allowed());
    }

    #[test]
    fn blocks_downgrades_and_unverifiable_versions() {
        for (current, target) in [
            ("0.1.0-alpha.10", "0.1.0-alpha.9"),
            ("0.1.0-beta.1", "0.1.0-alpha.30"),
            ("0.1.0", "0.1.0-rc.1"),
            ("1.0.0", "0.99.0"),
        ] {
            let plan = Plan::detect(current, target);
            assert_eq!(plan, Plan::NewerInstalled);
            assert!(!plan.allowed());
            assert!(Plan::detect(target, current).allowed());
        }
        assert!(!Plan::detect("?", "0.1.0").allowed());
        assert!(!Plan::detect("0.1.0", "bad").allowed());
    }
}
