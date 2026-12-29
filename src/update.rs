//! Accept only a newer release from the official repository. Neither the
//! executable path nor a download host comes from a server response.
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const INSTALLER: &str = "shortcnt-windows-x64-setup.exe";
pub const LIMIT: usize = 32 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    size: usize,
    digest: Option<String>,
}

#[derive(Debug)]
pub struct Package {
    pub version: Version,
    size: usize,
    sha: [u8; 32],
}

impl Package {
    pub fn select(data: &[u8], current: &str) -> Result<Option<Self>, &'static str> {
        let current = Version::parse(current).map_err(|_| "version")?;
        let releases: Vec<Release> = serde_json::from_slice(data).map_err(|_| "metadata")?;
        let candidate = releases
            .into_iter()
            .filter_map(|release| {
                let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
                if release.draft
                    || !version.build.is_empty()
                    || current.pre.is_empty() && (release.prerelease || !version.pre.is_empty())
                    || !version.cmp_precedence(&current).is_gt()
                {
                    return None;
                }
                Some((version, release.assets))
            })
            .max_by(|a, b| a.0.cmp_precedence(&b.0));
        let Some((version, assets)) = candidate else {
            return Ok(None);
        };
        let asset = assets
            .into_iter()
            .find(|a| a.name == INSTALLER)
            .ok_or("asset")?;
        let sha = asset
            .digest
            .as_deref()
            .and_then(|s| s.strip_prefix("sha256:"))
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("digest")?;
        if !(1..=LIMIT).contains(&asset.size) {
            return Err("size");
        }
        let mut digest = [0u8; 32];
        for (i, byte) in digest.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&sha[2 * i..2 * i + 2], 16).map_err(|_| "digest")?;
        }
        Ok(Some(Self {
            version,
            size: asset.size,
            sha: digest,
        }))
    }

    pub fn verify(&self, data: &[u8]) -> bool {
        self.size == data.len() && data.starts_with(b"MZ") && Sha256::digest(data)[..] == self.sha
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, pre: bool) -> serde_json::Value {
        json!({"tag_name":tag,"draft":false,"prerelease":pre,"assets":[{
            "name":INSTALLER,"size":3,"digest":"sha256:a3bd788ccdb968f5c1d674c899a4b2fb5aa052ff41772ea2b9a26c38dbb9c134"
        }]})
    }

    #[test]
    fn channel_and_precedence_are_enforced() {
        let mut draft = release("v9.0.0", false);
        draft["draft"] = true.into();
        let list = json!([
            release("v0.1.0-alpha.10", true),
            release("v0.1.0-alpha.9", true),
            release("v0.1.0-alpha.11", true),
            draft,
            release("v/../bad", false)
        ])
        .to_string();
        assert_eq!(
            Package::select(list.as_bytes(), "0.1.0-alpha.4")
                .unwrap()
                .unwrap()
                .version
                .to_string(),
            "0.1.0-alpha.11"
        );
        assert!(
            Package::select(list.as_bytes(), "0.1.0-alpha.11")
                .unwrap()
                .is_none()
        );
        assert!(Package::select(list.as_bytes(), "0.0.9").unwrap().is_none());
    }

    #[test]
    fn missing_digest_and_modified_payload_are_rejected() {
        let mut list = json!([release("v1.0.0", false)]);
        let package = Package::select(list.to_string().as_bytes(), "0.1.0")
            .unwrap()
            .unwrap();
        assert!(package.verify(b"MZ1"));
        assert!(!package.verify(b"MZ2"));
        assert!(!package.verify(b"MZ1x"));
        list[0]["assets"][0]["digest"] = serde_json::Value::Null;
        assert!(Package::select(list.to_string().as_bytes(), "0.1.0").is_err());
        assert!(Package::select(b"not JSON", "0.1.0").is_err());
    }
}
