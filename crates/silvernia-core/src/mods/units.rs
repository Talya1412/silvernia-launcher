use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum UnitKind {
    Pak,
    Asi,
    Ue4ssLua,
    Ue4ssRuntime,
    SpfPlugin,
    SpfMod,
    ProxyDll,
    EngineIni,
    ReshadePreset,
    Xxmi,
    Exe,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub kind: UnitKind,
    pub stem: String,
    pub files: Vec<String>,
    pub dir: String,
    pub meta: Value,
}

impl Unit {
    pub fn to_json(&self) -> Value {
        json!({
            "kind": format!("{:?}", self.kind),
            "stem": self.stem,
            "files": self.files,
            "dir": self.dir,
            "meta": self.meta,
        })
    }
}

pub fn is_pak_ext(ext: &str) -> bool {
    matches!(ext, "pak" | "ucas" | "utoc")
}

pub fn ext_of(name: &str) -> String {
    name.rsplit('.').next().unwrap_or("").to_lowercase()
}

pub fn stem_of(name: &str) -> String {
    match name.rfind('.') {
        Some(i) => name[..i].to_string(),
        None => name.to_string(),
    }
}

pub fn base_name(rel: &str) -> &str {
    rel.rsplit(['/', '\\']).next().unwrap_or(rel)
}

pub fn dir_name(rel: &str) -> &str {
    match rel.rfind(['/', '\\']) {
        Some(i) => &rel[..i],
        None => "",
    }
}
