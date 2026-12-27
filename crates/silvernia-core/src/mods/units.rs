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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_and_extension_helpers() {
        assert!(is_pak_ext("pak"));
        assert!(is_pak_ext("ucas"));
        assert!(is_pak_ext("utoc"));
        assert!(!is_pak_ext("PAK"), "case-sensitive lowercase match");
        assert!(!is_pak_ext("asi"));
        assert!(!is_pak_ext(""));

        assert_eq!(ext_of("Foo.BAR.Pak"), "pak");
        assert_eq!(ext_of("noext"), "noext");

        assert_eq!(stem_of("a.b.pak"), "a.b");
        assert_eq!(stem_of("noext"), "noext");

        assert_eq!(base_name("dir/sub\\file.pak"), "file.pak");
        assert_eq!(base_name("file.pak"), "file.pak");

        assert_eq!(dir_name("dir/sub/file.pak"), "dir/sub");
        assert_eq!(dir_name("file.pak"), "");
    }

    #[test]
    fn unit_to_json_serializes_all_fields() {
        let u = Unit {
            kind: UnitKind::SpfMod,
            stem: "s".into(),
            files: vec!["a.pak".into()],
            dir: "d".into(),
            meta: json!({"k": 1}),
        };
        let j = u.to_json();
        assert_eq!(j["kind"], json!("SpfMod"));
        assert_eq!(j["stem"], json!("s"));
        assert_eq!(j["files"], json!(["a.pak"]));
        assert_eq!(j["dir"], json!("d"));
        assert_eq!(j["meta"]["k"], json!(1));
    }
}
