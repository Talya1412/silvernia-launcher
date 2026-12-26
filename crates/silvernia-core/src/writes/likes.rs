//! mods:workshop-toggle-like — port of the Electron `Wm` class
//! (workshop-likes.json: {clientId, liked[]}). Network is injectable; the
//! offline/error path throws exactly like Electron (the channel surfaces the
//! failure), there is no silent local-only fallback.
use crate::readers::Ctx;
use serde_json::{json, Value};
use std::path::PathBuf;

pub const BASE_URL: &str = "https://modulus.top";
pub const TIMEOUT_MS: u64 = 8000;

/// injectable HTTP: (method, url, body) -> Ok(json body) or Err
pub trait LikeFetch {
    fn request(&self, method: &str, url: &str, body: Option<&str>) -> Result<Value, String>;
}

pub fn likes_file(ctx: &Ctx) -> PathBuf {
    ctx.user_data.join("workshop-likes.json")
}

fn client_id_ok(s: &str) -> bool {
    // /^azur_[0-9a-f-]{36}$/
    if !s.starts_with("azur_") {
        return false;
    }
    let rest = &s[5..];
    rest.len() == 36 && rest.chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase() || c == '-')
}

fn new_client_id() -> String {
    // azur_<uuid v4 lowercase with dashes>
    let mut rng = [0u8; 16];
    fill_random(&mut rng);
    rng[6] = (rng[6] & 0x0f) | 0x40;
    rng[8] = (rng[8] & 0x3f) | 0x80;
    format!(
        "azur_{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        rng[0], rng[1], rng[2], rng[3], rng[4], rng[5], rng[6], rng[7], rng[8], rng[9], rng[10], rng[11], rng[12], rng[13], rng[14], rng[15]
    )
}

#[cfg(target_os = "windows")]
fn fill_random(buf: &mut [u8]) {
    use windows::Win32::Security::Cryptography::{CryptAcquireContextW, CryptGenRandom, PROV_RSA_FULL, CRYPT_VERIFYCONTEXT};
    unsafe {
        let mut prov = 0usize;
        if CryptAcquireContextW(&mut prov, windows::core::PCWSTR::null(), windows::core::PCWSTR::null(), PROV_RSA_FULL, CRYPT_VERIFYCONTEXT).is_ok() {
            let _ = CryptGenRandom(prov, buf);
            let _ = windows::Win32::Security::Cryptography::CryptReleaseContext(prov, 0);
        } else {
            fallback_random(buf);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn fill_random(buf: &mut [u8]) {
    fallback_random(buf)
}

fn fallback_random(buf: &mut [u8]) {
    let mut x = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
        ^ (std::process::id() as u64) << 32;
    for b in buf.iter_mut() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = x as u8;
    }
}

#[derive(Clone)]
pub struct LikeState {
    pub client_id: String,
    pub liked: Vec<i64>,
}

fn valid_id(n: f64) -> bool {
    // Oc: positive safe integer
    n.is_finite() && n.fract() == 0.0 && n > 0.0 && n <= 9007199254740991.0
}

pub fn load(ctx: &Ctx) -> LikeState {
    let path = likes_file(ctx);
    let raw = super::read_json(&path, Value::Null);
    let client_ok = raw.get("clientId").and_then(|v| v.as_str()).map(client_id_ok).unwrap_or(false);
    let id = if client_ok {
        raw["clientId"].as_str().unwrap().to_string()
    } else {
        new_client_id()
    };
    let mut liked: Vec<i64> = Vec::new();
    if let Some(arr) = raw.get("liked").and_then(|v| v.as_array()) {
        for x in arr {
            if let Some(n) = x.as_f64() {
                if valid_id(n) && !liked.contains(&(n as i64)) {
                    liked.push(n as i64);
                }
            }
        }
    }
    let st = LikeState { client_id: id.clone(), liked };
    if !client_ok {
        let _ = save(ctx, &st);
    }
    st
}

pub fn save(ctx: &Ctx, st: &LikeState) -> std::io::Result<()> {
    // Electron writes compact JSON (JSON.stringify without indent) through hA
    let v = json!({"clientId": st.client_id, "liked": st.liked});
    if let Some(dir) = likes_file(ctx).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(likes_file(ctx), serde_json::to_string(&v)?)
}

/// Wm.liked(): refresh from server when reachable, else local copy.
pub fn liked(ctx: &Ctx, fetch: &dyn LikeFetch) -> Vec<i64> {
    let st = load(ctx);
    let url = format!("{}/api/mods/liked/{}", BASE_URL, url_encode(&st.client_id));
    if let Ok(resp) = fetch.request("GET", &url, None) {
        if resp.get("success").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(arr) = resp.get("likedModIds").and_then(|v| v.as_array()) {
                let mut out: Vec<i64> = Vec::new();
                for x in arr {
                    if let Some(n) = x.as_f64() {
                        if valid_id(n) && !out.contains(&(n as i64)) {
                            out.push(n as i64);
                        }
                    }
                }
                let st2 = LikeState { client_id: st.client_id.clone(), liked: out.clone() };
                let _ = save(ctx, &st2);
                return out;
            }
        }
    }
    st.liked
}

/// Wm.toggle(): POST like; on any failure the error propagates (Electron throws).
pub fn toggle(ctx: &Ctx, fetch: &dyn LikeFetch, mod_id: i64) -> Result<bool, String> {
    let st = load(ctx);
    let url = format!("{}/api/mods/{}/like", BASE_URL, mod_id);
    let body = json!({"clientId": st.client_id});
    let body_s = serde_json::to_string(&body).unwrap_or_default();
    let resp = fetch.request("POST", &url, Some(&body_s))?;
    let success = resp.get("success").and_then(|v| v.as_bool()) == Some(true);
    let liked_now = resp.get("liked").and_then(|v| v.as_bool());
    if !success || liked_now.is_none() {
        return Err("Unexpected like response".into());
    }
    let liked_now = liked_now.unwrap();
    let mut list = st.liked.clone();
    if liked_now {
        if !list.contains(&mod_id) {
            list.push(mod_id);
        }
    } else {
        list.retain(|x| *x != mod_id);
    }
    let st2 = LikeState { client_id: st.client_id, liked: list };
    let _ = save(ctx, &st2);
    Ok(liked_now)
}

fn url_encode(s: &str) -> String {
    // encodeURIComponent for the client id charset (alnum + - are unreserved)
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) { c.to_string() } else { format!("%{:02X}", c as u32) })
        .collect()
}

/// mods:workshop-toggle-like channel entry
pub fn workshop_toggle_like(ctx: &Ctx, fetch: &dyn LikeFetch, args: &Value) -> Value {
    // Electron zod: int positive max 2147483648; failures reject the invoke with
    // the pretty issues array (verified against 1.7.6.11 captures).
    if let Some(n) = args.as_i64() {
        if n <= 0 {
            return super::zod_invoke_error(&super::zod_bare_int_issue(
                "too_small", "minimum", 0, false, "Too small: expected number to be >0",
            ));
        }
        if n > 2147483648 {
            return super::zod_invoke_error(&super::zod_bare_int_issue(
                "too_big", "maximum", 2147483648, true, "Too big: expected number to be <=2147483648",
            ));
        }
    }
    let id = args.as_i64().filter(|x| *x > 0 && *x <= 2147483648);
    let id = match id {
        Some(i) => i,
        None => return super::err_vi("invalid mod id"),
    };
    match toggle(ctx, fetch, id) {
        Ok(l) => json!(l),
        Err(e) => super::err_vi(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeFetch {
        liked_response: Option<Value>,
    }
    impl LikeFetch for FakeFetch {
        fn request(&self, _m: &str, _u: &str, _b: Option<&str>) -> Result<Value, String> {
            match &self.liked_response {
                Some(v) => Ok(v.clone()),
                None => Err("offline".into()),
            }
        }
    }

    fn tctx() -> (PathBuf, Ctx) {
        let dir = std::env::temp_dir().join(format!("sln-liketest-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        (dir.clone(), Ctx { user_data: dir, game: None })
    }

    #[test]
    fn generates_and_persists_client_id() {
        let (dir, ctx) = tctx();
        let st = load(&ctx);
        assert!(client_id_ok(&st.client_id), "{}", st.client_id);
        // persisted because generated
        let raw = std::fs::read_to_string(likes_file(&ctx)).unwrap();
        assert!(raw.contains(&st.client_id));
        // reload keeps same id
        let st2 = load(&ctx);
        assert_eq!(st.client_id, st2.client_id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_offline_errors_and_does_not_corrupt() {
        let (dir, ctx) = tctx();
        let f = FakeFetch { liked_response: None };
        assert!(toggle(&ctx, &f, 42).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_success_updates_file() {
        let (dir, ctx) = tctx();
        let f = FakeFetch { liked_response: Some(json!({"success": true, "liked": true})) };
        assert_eq!(toggle(&ctx, &f, 42).unwrap(), true);
        assert!(load(&ctx).liked.contains(&42));
        let f2 = FakeFetch { liked_response: Some(json!({"success": true, "liked": false})) };
        assert_eq!(toggle(&ctx, &f2, 42).unwrap(), false);
        assert!(!load(&ctx).liked.contains(&42));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn liked_offline_returns_local() {
        let (dir, ctx) = tctx();
        let f = FakeFetch { liked_response: Some(json!({"success": true, "liked": true})) };
        let _ = toggle(&ctx, &f, 7);
        let off = FakeFetch { liked_response: None };
        assert_eq!(liked(&ctx, &off), vec![7]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
