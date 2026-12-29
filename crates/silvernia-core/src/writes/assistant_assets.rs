//! Pinned public assistant artifacts and signed script-update metadata.
//! Data here is public release metadata only: no credentials, machine paths, or user data.
use serde_json::Value;

pub const VERSION: &str = "0.0.35";
pub const APP: &str = "data/apps/ok-sp";
pub const MARK: &str = ".silver-toolbox-install";
pub const EXE: &str = "ok-sp.exe";
pub const SCRIPT: &str = "toolbox-scripts.spscripts";
pub const MIN_SCRIPT_VERSION: &str = "1.0.0";
pub const KEY: &str = "MCowBQYDK2VwAyEAMpD7cLsnkwC0O7iRwEv6Rc3zYoIfbl1WrtuN/NXDsKM=";
pub const RELEASE_BASE: &str = "https://dl.modulus.top/releases/silverpalace-toolbox/";
pub const ASSISTANT_BASE: &str = "https://dl.modulus.top/releases/silverpalace-toolbox/assistants/";

pub const FULL_MARK: &str = "b045729b55b9f0f9799b8de621b0a65512f0bcf059430a483ae86986600977cf";
pub const LITE_MARK: &str = "cd0c97fd5e67b39797271d4efcd9b910c98616e938eb0b39e0a2c0cd0b224f8b";
pub const LITE_LEGACY_MARK: &str =
    "3411073ea64c5a1d4bd769c31b8b7e12c20a53efe376fbdd4d51ca735830e7dd";
pub const LEGACY_FULL_MARK: &str =
    "33fe684c0c21721e4461b526a3c69a5e2a965b0f9e98dae3d24e28bcc5a9affc";

pub struct Pin {
    pub edition: &'static str,
    pub version: &'static str,
    pub zip: &'static str,
    pub bytes: u64,
    pub archive: &'static str,
    pub mark: &'static str,
    pub manifest: &'static str,
    pub launcher: Option<&'static str>,
    pub activity: Option<(u64, &'static str, &'static str)>,
    pub required: &'static [&'static str],
}

pub const FULL: Pin = Pin {
    edition: "full",
    version: VERSION,
    zip: "silver-assistant-full-v0.0.35.zip",
    bytes: 211_498_808,
    archive: "f3f21a009a0464b53ce6e87ac9f926a7800ad42251951d89df617f6a9ac5eeeb",
    mark: FULL_MARK,
    manifest: "f7cf66eca96ce397292974a9c6a84d8e82df385f02fedaee11dd5006af277b5e",
    launcher: Some("7a730afb22727497d01f881fcdb583963bbe588f5b91cff3daa4e1cace371f03"),
    activity: Some((
        4_561_031,
        "151640b009dd59b88a9c0d4f4cb804e1a4c85ea6932d8d054386aeffbe10ea3d",
        "silverpalace-auto-677bf7e4d415ffaef5ebe18c82acee1a525368ed.zip",
    )),
    required: &[
        EXE,
        SCRIPT,
        "data/apps/ok-sp/app.json",
        "data/apps/ok-sp/working/main.py",
        "data/apps/ok-sp/python/pythonw.exe",
    ],
};

pub const LITE: Pin = Pin {
    edition: "lite",
    version: VERSION,
    zip: "silver-assistant-lite-v0.0.35.zip",
    bytes: 137_463_034,
    archive: LITE_MARK,
    mark: LITE_MARK,
    manifest: "5ed1e730f0a79e00bfd2d15ba12d195309e50e974ebcef8208c641ad9d06b6ff",
    launcher: None,
    activity: Some((
        688_831,
        "884e2df8ab3fdc04a885289bc1200bb49bfa546fc595e8211d45670a6868ff5d",
        "silverpalace-auto-lite.zip",
    )),
    required: &[
        SCRIPT,
        "data/apps/ok-sp/app.json",
        "data/apps/ok-sp/working/main.py",
        "data/apps/ok-sp/python/pythonw.exe",
        "data/apps/ok-sp/toolbox-lite-manifest.json",
        "silverpalace-auto-lite.zip",
    ],
};

pub const SCRIPT_INDEXES: [&str; 1] =
    ["https://dl.modulus.top/releases/silverpalace-toolbox/modules/modules.json"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptOffer {
    pub version: String,
    pub size: u64,
    pub sha256: String,
    pub url: String,
}

fn semver(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()))
}

fn hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn offer_from(v: &Value) -> Option<ScriptOffer> {
    let version = v["version"].as_str()?.to_string();
    let size = v["size"].as_u64()?;
    let sha256 = v["sha256"].as_str()?.to_string();
    let path = v["path"].as_str()?;
    let expected = format!("modules/assistant-scripts/{version}/assistant-scripts.spscripts");
    if !semver(&version)
        || !(1..=4 * 1024 * 1024).contains(&size)
        || !hex64(&sha256)
        || path != expected
    {
        return None;
    }
    Some(ScriptOffer {
        version,
        size,
        sha256,
        url: format!("{RELEASE_BASE}{path}"),
    })
}

/// Parse the signed public module catalog. Only the exact assistant-scripts
/// module and its versioned release path are accepted; the outer envelope and
/// catalog signature are verified by the caller before this parser is used.
pub fn parse_script_offer(manifest: &str) -> Option<ScriptOffer> {
    let root: Value = serde_json::from_str(manifest).ok()?;
    let modules = root["modules"].as_array()?;
    let mut candidates = Vec::new();
    for entry in modules {
        if entry["id"].as_str() == Some("assistant-scripts") {
            candidates.push(offer_from(entry)?);
        }
    }
    candidates.sort_by(|a, b| crate::catalog::semver_cmp(&b.version, &a.version).cmp(&0));
    candidates.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn script_offer_confines_locations_and_hashes() {
        let path = "modules/assistant-scripts/1.2.3/assistant-scripts.spscripts";
        let good = json!({"id":"assistant-scripts","version":"1.2.3","size":123,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","path":path});
        let offer = offer_from(&good).unwrap();
        assert_eq!(offer.url, format!("{RELEASE_BASE}{path}"));
        for bad in [
            json!({"id":"assistant-scripts","version":"1.2.3","size":123,"sha256":"AAaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","path":path}),
            json!({"id":"assistant-scripts","version":"1.2.3","size":123,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","path":"modules/assistant-scripts/1.2.4/assistant-scripts.spscripts"}),
            json!({"id":"assistant-scripts","version":"1.2.3","size":123,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","path":"assistant-scripts.spscripts"}),
        ] {
            assert!(offer_from(&bad).is_none());
        }
        let catalog = json!({"modules":[{"id":"other","version":"9.9.9","size":1,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","path":"modules/other/9.9.9/other.spscripts"},good]});
        assert_eq!(
            parse_script_offer(&catalog.to_string()).unwrap().version,
            "1.2.3"
        );
    }
}
