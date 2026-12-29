//! MODULUS 1.7.7 `vw`. Only inspect the selected game's top-level Paks.
use super::{la_validate, start_via_shim, LaunchCtx, LaunchOutcome, GAME_SWITCHED, P};
use serde_json::json;
use std::{fs, io::Read, path::Path};

const FILES: [&str; 5] = [
    "pakchunk0-Project-WindowsClient.pak",
    "pakchunk0-Project-WindowsClient.utoc",
    "pakchunk0-Project-WindowsClient.ucas",
    "global.utoc",
    "global.ucas",
];

fn readable(path: &Path) -> bool {
    la_validate(path).is_ok()
        && path.is_file()
        && fs::File::open(path)
            .and_then(|mut f| f.read_exact(&mut [0]))
            .is_ok()
}

fn issues(root: &Path) -> Vec<&'static str> {
    let paks = root.join("SilverPalace/Content/Paks");
    let Ok(entries) = fs::read_dir(&paks) else {
        return vec!["Content/Paks"];
    };
    let mut found = [false; 5];
    let mut valid = [false; 5];
    let (mut script, mut variant) = (false, false);
    for entry in entries {
        let Ok(entry) = entry else {
            return vec!["Content/Paks"];
        };
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if let Some(i) = FILES.iter().position(|f| name.eq_ignore_ascii_case(f)) {
            found[i] = true;
            valid[i] = readable(&entry.path());
        } else {
            script |= name == "pakchunk0_scriptrelease-windowsclient.pak";
            if !variant && name.ends_with(".pak") {
                variant = readable(&entry.path());
            }
        }
    }
    if !found[..3].contains(&true) && !(script && found[3]) {
        return if variant { vec![] } else { vec!["*.pak"] };
    }
    FILES
        .into_iter()
        .zip(valid)
        .filter_map(|(f, ok)| (!ok).then_some(f))
        .collect()
}

fn official<'a>(lcx: &'a LaunchCtx<'_>) -> Option<&'a str> {
    let exe = lcx.launcher_exe.as_deref()?;
    let path = Path::new(exe);
    if !path.is_absolute() || !readable(path) {
        return None;
    }
    let info = crate::game::yn(path)?;
    let root = Path::new(&lcx.game_root);
    let (region, platform, _) = crate::deploy::pa_identity(root);
    (info.exe == path && crate::game::ks(&info, root, &region, platform.as_deref())).then_some(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_and_readability() {
        let root = crate::testutil::unique_dir("launch_layouts");
        let paks = root.join("SilverPalace/Content/Paks");
        assert_eq!(issues(&root), ["Content/Paks"]);
        fs::create_dir_all(&paks).unwrap();
        assert_eq!(issues(&root), ["*.pak"]);
        fs::write(paks.join("other.PAK"), b"x").unwrap();
        assert!(issues(&root).is_empty());
        fs::write(paks.join("pakchunk0_scriptrelease-windowsclient.pak"), b"x").unwrap();
        fs::write(paks.join("global.utoc"), b"x").unwrap();
        assert_eq!(issues(&root).len(), 4);
        for f in FILES {
            fs::write(paks.join(f), b"x").unwrap();
        }
        assert!(issues(&root).is_empty());
        fs::write(paks.join(FILES[1]), b"").unwrap();
        fs::remove_file(paks.join(FILES[4])).unwrap();
        fs::create_dir(paks.join(FILES[4])).unwrap();
        assert_eq!(issues(&root), [FILES[1], FILES[4]]);
        fs::remove_dir_all(root).unwrap();
    }
}

pub(super) fn check(
    lcx: &LaunchCtx,
    fast: bool,
    stage: &dyn Fn(&str),
) -> Result<Option<LaunchOutcome>, P> {
    let changed = || P::new("state", GAME_SWITCHED.0, GAME_SWITCHED.1);
    let decision = lcx.mw;
    let action = decision.and_then(|d| d["action"].as_str());
    let repair_only = action == Some("launcherOnly");
    // Carry the game confirmation separately across a subsequent mod dialog.
    let confirmation = match action {
        Some("launcherOnly" | "continueGame") => decision.map(|d| &d["token"]),
        Some("repair" | "skip") => decision.and_then(|d| d.get("gameToken")),
        None if decision.is_none() => None,
        _ => return Err(changed()),
    };
    let missing = issues(Path::new(&lcx.game_root));
    if missing.is_empty() {
        return if confirmation.is_some() {
            Err(changed())
        } else {
            Ok(None)
        };
    }
    let launcher = official(lcx);
    let token = crate::mods::modpaths::de_hash(
        &json!([
            "game-files",
            lcx.game_root,
            fast,
            lcx.launcher_exe,
            launcher,
            missing
        ])
        .to_string(),
    );
    if let Some(value) = confirmation {
        if value != &token {
            return Err(changed());
        }
        if !repair_only {
            return Ok(None);
        }
        let exe = launcher.ok_or_else(changed)?;
        stage("repair");
        start_via_shim(lcx, exe)?;
        return Ok(Some(LaunchOutcome {
            result: json!({"panelKey":"","launcherOnly":true}),
            logs: vec![(
                "已单独打开官方启动器，请使用游戏文件修复功能。".into(),
                "Đã mở riêng trình khởi chạy chính thức để sửa tệp game.".into(),
            )],
        }));
    }
    let list = missing.join("\n");
    let zh = format!("游戏的 Content/Paks 中有文件缺失、为空或无法读取，启动时可能出现 SilverPalace.uproject 报错。请核对游戏目录，并用官方启动器或所属平台修复游戏文件。无需新建 .uproject。\n\n{list}");
    let vi = format!("Một số tệp trong Content/Paks bị thiếu, trống hoặc không đọc được. Game có thể báo lỗi SilverPalace.uproject. Kiểm tra thư mục game và sửa tệp bằng trình khởi chạy chính thức hoặc nền tảng cài đặt. Không tạo tệp .uproject.\n\n{list}");
    let en = format!("Some files in Content/Paks are missing, empty or unreadable. This can cause a SilverPalace.uproject error. Check the game folder and repair game files in the official launcher or store client. Do not create a .uproject file.\n\n{list}");
    Ok(Some(LaunchOutcome {
        result: json!({"panelKey":"","gameWarning":{
            "level":"warn","token":token,"official":launcher.is_some(),
            "title":{"zh":"请检查白银之城游戏资源","vi":"Kiểm tra tệp game Silver Palace","en":"Check Silver Palace game files"},
            "detail":{"zh":zh,"vi":vi,"en":en}
        }}),
        logs: vec![(zh, vi)],
    }))
}
