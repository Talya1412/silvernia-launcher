use std::collections::BTreeMap;

#[derive(Default, Debug)]
pub struct Ini {
    pub sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut ini = Ini::default();
        let mut section = String::new();
        ini.sections.insert(section.clone(), BTreeMap::new());
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].to_string();
                ini.sections.entry(section.clone()).or_default();
                continue;
            }
            if let Some(eq) = line.find('=') {
                let key = line[..eq].trim().to_string();
                let value = line[eq + 1..].trim().to_string();
                ini.sections.entry(section.clone()).or_default().insert(key, value);
            }
        }
        ini
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections.get(section)?.get(key).map(|s| s.as_str())
    }

    pub fn get_bool(&self, section: &str, key: &str, default: bool) -> bool {
        match self.get(section, key) {
            Some("1") => true,
            Some("0") => false,
            Some(v) => v.eq_ignore_ascii_case("true"),
            None => default,
        }
    }

    pub fn get_num<T: std::str::FromStr>(&self, section: &str, key: &str, default: T) -> T {
        self.get(section, key).and_then(|v| v.parse::<T>().ok()).unwrap_or(default)
    }
}

pub fn read_ini(path: &std::path::Path) -> Option<Ini> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(Ini::parse(&text))
}

pub fn parse_all(text: &str) -> serde_json::Map<String, serde_json::Value> {
    let ini = Ini::parse(text);
    let mut out = serde_json::Map::new();
    for (sec, kv) in ini.sections {
        let mut obj = serde_json::Map::new();
        for (k, v) in kv {
            obj.insert(k, serde_json::Value::String(v));
        }
        out.insert(sec, serde_json::Value::Object(obj));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_and_keys() {
        let ini = Ini::parse("[GENERAL]\nFoo=bar\n; comment\n[OVERLAY]\nShowClock=0\n");
        assert_eq!(ini.get("GENERAL", "Foo"), Some("bar"));
        assert!(!ini.get_bool("OVERLAY", "ShowClock", true));
        assert_eq!(ini.get_num("OVERLAY", "Missing", 7u32), 7);
    }

    #[test]
    fn handles_no_section_and_whitespace() {
        let ini = Ini::parse(" loose = yes \n[ A ]\nk = v with spaces \n");
        assert_eq!(ini.get("", "loose"), Some("yes"));
        assert_eq!(ini.get(" A ", "k"), Some("v with spaces"));
    }

    #[test]
    fn strips_utf8_bom_before_first_section() {
        let ini = Ini::parse("\u{feff}[GENERAL]\nKey=Val\n");
        assert_eq!(ini.get("GENERAL", "Key"), Some("Val"));
        assert!(ini.get("", "Key").is_none(), "BOM must not swallow the first section");
    }
}
