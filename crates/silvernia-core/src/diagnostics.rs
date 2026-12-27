mod log_window;

use crate::deploy as dp;
use crate::readers::Ctx;
use serde_json::{json, Value};
use std::path::Path;

const EN_FG: (&str, &str) = (
    "请优先在游戏画面设置中开启内置帧生成，并关闭 ReShade DLSS5 插件的帧生成。仅在内置功能不可用时使用插件，两者请勿同时开启。",
    "Ưu tiên bật tạo khung hình trong cài đặt đồ họa của Silver Palace và tắt bên plugin ReShade DLSS5 (không bật cả hai cùng lúc).",
);

fn en() -> Value {
    json!({"zh": EN_FG.0, "en": EN_FG.1})
}

fn re(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).unwrap()
}

// Each fixed log pattern is compiled once per call site, not once per line.
macro_rules! log_re {
    ($pattern:literal) => {{
        static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| regex::Regex::new($pattern).unwrap())
    }};
}

fn nh(text: &str) -> Vec<Value> {
    let mut a: Option<String> = None;
    let mut e: Option<String> = None;
    let mut i: Option<String> = None;
    for s in text.split("\r\n").flat_map(|l| l.split('\n')) {
        if let Some(x) = log_re!(r"NR-RUNTIME\b.*\bkernels=(\S+)").captures(s) {
            i = Some(x[1].to_string());
        }
        if let Some(x) = log_re!(r"(?i)(?:NR-CREATE\b|NR-RUNTIME\b.*create_refused_everywhere=1|DLSS-NR.*CreateFeature\(18\)|NR (?:diagnostic|compatibility):? CreateFeature\(18\)).*?(?:result=|failed\s+)(0x[\da-f]+)").captures(s) {
            a = Some(x[1].to_lowercase());
            if u64::from_str_radix(a.as_deref().unwrap_or("0x0").trim_start_matches("0x"), 16).unwrap_or(0) >= 3134193664 {
                // Prefer the most recent explicit reason, not the first.
                e = log_re!(r"\bcode=([\w-]+)").captures(s).map(|c| c[1].to_string()).or(e);
            } else {
                e = None;
            }
        }
        if s.contains("DLSS-NR: feature created") && log_re!(r"DLSS-NR: feature created\b").is_match(s) {
            a = Some("0x1".into());
            e = None;
        }
    }
    let a = match a {
        Some(v) => v,
        None => return vec![],
    };
    let num = u64::from_str_radix(a.trim_start_matches("0x"), 16).unwrap_or(0);
    if num < 3134193664 {
        return vec![];
    }
    let not_supported = num == 3134193665;
    let title = if not_supported {
        dp::q("神经渲染运行库不支持当前环境", "Môi trường hiện tại không hỗ trợ Neural Rendering")
    } else {
        dp::q("神经渲染创建失败", "Không khởi tạo được Neural Rendering")
    };
    let eprefix = e.map(|x| format!("{} · ", x)).unwrap_or_default();
    let kernels = i.map(|k| (format!("，内核 {}", k), format!(", kernels {}", k))).unwrap_or_default();
    let ztail = if not_supported {
        "NGX 返回 FeatureNotSupported。请核对 NR 运行库的显卡架构兼容性与驱动支持。更新画质包后会替换运行库。"
    } else {
        "请导出反馈包，核对运行库、驱动和创建参数。"
    };
    let etail = if not_supported {
        "NGX returned FeatureNotSupported. Check the NR runtime’s GPU architecture and driver support. Updating the quality pack replaces the runtime."
    } else {
        "Export feedback to check the runtime, driver and creation parameters."
    };
    vec![json!({
        "level": "bad",
        "title": title,
        "detail": dp::q(&format!("{}{}{}。{}", eprefix, a, kernels.0, ztail), &format!("{}{}{}. {}", eprefix, a, kernels.1, etail))
    })]
}

fn yh(mut vals: Vec<f64>) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let e = vals.len() / 2;
    if vals.len() % 2 == 1 {
        Some(vals[e])
    } else {
        Some((vals[e - 1] + vals[e]) / 2.0)
    }
}

fn bh(t: f64) -> Value {
    let e = t.round() as i64;
    if t >= 60.0 {
        return json!({"level": "ok", "title": dp::q(&format!("帧生成前的原生帧率约 {} fps", e), &format!("FPS gốc trước khi tạo khung hình: ~{} fps", e)), "detail": dp::q("高于 60 fps，生成的画面不容易出现残影。", "Trên 60 fps nên hình ảnh nội suy ít bị bóng mờ.")});
    }
    let i_zh = "可降低游戏分辨率或画质，或在 DLSS5 面板把渲染比例调低（如 0.667）、处理次数改为 1 次。";
    let i_en = "Thử hạ độ phân giải hoặc chất lượng đồ họa, hoặc trong bảng DLSS5 hạ tỉ lệ render (ví dụ 0.667) và để 1 pass.";
    if t >= 50.0 {
        return json!({"level": "info", "title": dp::q(&format!("原生帧偏低（约 {} fps）", e), &format!("FPS gốc hơi thấp (~{} fps)", e)), "detail": json!({"zh": format!("快速转动镜头时可能有轻微残影，60 fps 以上更干净。{}", i_zh), "en": format!("Xoay camera nhanh có thể hơi bóng mờ; trên 60 fps sẽ sạch hơn. {}", i_en)})});
    }
    json!({"level": "warn", "title": dp::q("原生帧太低会有残影", "Native frame rate too low: expect ghosting"), "detail": json!({"zh": format!("帧生成前只有约 {} fps（建议 60 以上）。{}", e, i_zh), "en": format!("Trước khi tạo khung hình chỉ khoảng {} fps (khuyến nghị trên 60). {}", e, i_en)})})
}

pub struct FpsRow {
    pub real: f64,
    pub out: f64,
    pub shown: Option<f64>,
    pub fps: Option<f64>,
}

pub fn lh(text: &str, has_fg_stats: bool) -> Vec<Value> {
    let mut out = nh(text);
    macro_rules! emit {
        ($level:expr, $title:expr, $detail:expr) => {
            out.push(json!({"level": $level, "title": $title, "detail": $detail}))
        };
    }
    let mut i: Option<(String, String, Option<String>)> = None;
    let mut n = false;
    let mut s = false;
    let mut a: u64 = 0;
    let mut o: u64 = 0;
    let mut big_i: f64 = 0.0;
    let mut r: f64 = 0.0;
    let mut c: Option<f64> = None;
    let mut e_: Option<f64> = None;
    let mut l: Option<bool> = None;
    let mut d = false;
    let mut big_q = false;
    let mut big_m = false;
    let mut h = false;
    let mut big_s: u64 = 0;
    let mut u: u64 = 0;
    let mut f: Option<String> = None;
    let mut cc = false;
    let mut k: Option<String> = None;
    let mut big_f = false;
    let mut y: Option<f64> = None;
    let mut big_l = false;
    let mut g: Option<(String, String)> = None;
    let mut x: Option<f64> = None;
    let mut rows: Vec<FpsRow> = vec![];
    for line in text.split("\r\n").flat_map(|l2| l2.split('\n')) {
        if line.contains("FG stats add-on") {
            cc = true;
        }
        if !line.contains("[DLSS5 NR]") {
            continue;
        }
        if let Some(v) = log_re!(r"comp=fg event=summary\b.*\bpresented_per_frame=([\d.]+)").captures(line) {
            y = v[1].parse().ok();
        }
        if log_re!(r"comp=streamline event=mapped result=ok").is_match(line) {
            big_l = true;
        }
        if let Some(v) = log_re!(r"reason=multiplier_clamped requested=(\d+) used=(\d+)").captures(line) {
            g = Some((v[1].to_string(), v[2].to_string()));
        }
        if let Some(v) = log_re!(r"comp=fg event=state .*generator=(\S+) why=(\S+)(.*xess_files=(\S+))?").captures(line) {
            i = Some((v[1].to_string(), v[2].to_string(), v.get(4).map(|m| m.as_str().to_string())));
        } else if log_re!(r"comp=xefg event=state result=ok loaded=1").is_match(line) {
            n = true;
        } else if log_re!(r"comp=xefg event=chain result=ok action=made").is_match(line) {
            s = true;
        } else if let Some(v) = log_re!(r"comp=fg event=rate .*frames=(\d+) .*presented=(\d+) .*phase=(\S+)").captures(line) {
            a += 1;
            k = Some(v[3].to_string());
            let p: Option<f64> = log_re!(r"\bt_ms=(\d+)").captures(line).and_then(|c2| c2[1].parse().ok());
            let tt = match (p, x) {
                (Some(p2), Some(x2)) => Some(p2 - x2),
                _ => None,
            };
            if let Some(p2) = p {
                x = Some(p2);
            }
            if v[3] == *"Generating" {
                o += 1;
                let frames: f64 = v[1].parse().unwrap_or(0.0);
                let presented: f64 = v[2].parse().unwrap_or(0.0);
                r += frames;
                big_i += presented;
                if l != Some(false) {
                    let shown = log_re!(r"\bshown_presents=(\d+)").captures(line).and_then(|c2| c2[1].parse::<f64>().ok());
                    let fps = match tt {
                        Some(t2) if (500.0..=3000.0).contains(&t2) && log_re!(r"\bfocused=1\b").is_match(line) => Some(frames * 1000.0 / t2),
                        _ => None,
                    };
                    rows.push(FpsRow { real: frames, out: presented, shown, fps });
                }
            }
        } else if let Some(v) = log_re!(r"comp=xefg event=frames frames=(\d+) resets=(\d+)").captures(line) {
            c = v[1].parse().ok();
            e_ = v[2].parse().ok();
        } else if let Some(v) = log_re!(r"NR-SETTINGS v1 event=effective .*\benabled=([01])(?:[\s,;]|$)").captures(line) {
            l = Some(&v[1] == "1");
        } else if log_re!(r"NR-SETTINGS v1 event=nondefault").is_match(line) {
            big_q = log_re!(r"\bNRFrameGen=[12]\b").is_match(line);
        } else if log_re!(r"NR-SETTINGS v1 event=change ").is_match(line) {
            if let Some(v) = log_re!(r"NeuralUplift:([01])->([01])(?:[\s,;]|$)").captures(line) {
                l = Some(&v[2] == "1");
                if l == Some(false) {
                    d = true;
                }
            }
            if let Some(v) = log_re!(r"NRFrameGen:([012])->([012])(?:[\s,;]|$)").captures(line) {
                big_q = &v[2] != "0";
                if big_q {
                    big_m = true;
                    if l == Some(false) {
                        h = true;
                    }
                }
            }
        } else if log_re!(r"NR-UI v1 event=panel commands=\S+ was_open=0 open=1").is_match(line) {
            big_s += 1;
        } else if log_re!(r"NR-UI v1 (input event=open|compose)").is_match(line) {
            u += 1;
        } else if let Some(v) = log_re!(r"NR-EXIT v1 event=(\S+)").captures(line) {
            if &v[1] != "terminate" {
                f = Some(v[1].to_string());
            }
        } else if line.contains("Smooth Motion is on") {
            big_f = true;
        }
    }
    if !big_q && !h && o == 0 {
        emit!("info", dp::q("建议使用游戏内置帧生成", "Ưu tiên tạo khung hình trong game"), en());
    } else {
        if i.is_none() && big_l {
            i = Some(("dlssg".into(), "chosen".into(), None));
        }
        if i.is_none() {
            emit!("bad", dp::q("DLSS5 插件没有选择帧生成引擎", "DLSS5 chưa chọn công cụ tạo khung hình"), dp::q("日志里没有 generator= 行。确认安装完整，并且进入过游戏场景。", "No generator= line in the log. Check the install and enter a game scene."));
        } else {
            let (g0, g1, g2) = i.clone().unwrap();
            if g0 == "xefg" {
                emit!("ok", dp::q("已选择 Intel XeSS 帧生成", "Intel XeSS frame generation selected"), dp::qi("generator=xefg why=chosen"));
            } else if g0 == "dlssg" && g1 == "chosen" {
                emit!("ok", dp::q("已选择 NVIDIA DLSS 帧生成", "NVIDIA DLSS Frame Generation selected"), dp::qi("generator=dlssg why=chosen"));
            } else if g0 == "dlssg" && g1 == "no_xess_files" {
                let p = g2.map(|x| format!("xess_files={}", x)).unwrap_or_else(|| format!("why={}", g1));
                emit!("warn", dp::q(&format!("帧生成引擎退回到 {}", g0), &format!("Frame generator fell back to {}", g0)), dp::q(&format!("Intel 运行库可能未正确安装（{}）。在「恢复与卸载」里恢复后重新安装。", p), &format!("The Intel runtime may be missing ({}). Restore, then install again.", p)));
            } else {
                emit!("warn", dp::q(&format!("帧生成引擎：{}（{}）", g0, g1), &format!("Frame generator: {} ({})", g0, g1)), dp::q("选择的引擎在这台电脑上不能运行，DLSS5 换用了其他引擎或关闭了帧生成。", "The selected engine cannot run on this PC; DLSS5 switched engines or turned frame generation off."));
            }
        }
        if n {
            emit!("ok", dp::q("Intel 运行库加载成功", "Intel runtime loaded"), dp::qi("comp=xefg loaded=1"));
        } else if i.as_ref().map(|x| x.0.as_str()) == Some("xefg") {
            emit!("bad", dp::q("Intel 运行库未加载", "Intel runtime not loaded"), dp::q("日志没有 loaded=1。", "The log has no loaded=1."));
        }
        if s {
            emit!("ok", dp::q("帧生成交换链已建立", "Frame generation swap chain created"), dp::qi("action=made"));
        }
        if big_f {
            emit!("bad", dp::q("NVIDIA Smooth Motion 开着", "Đang bật NVIDIA Smooth Motion"), en());
        }
        if o > 0 && big_i > r {
            let p = if r > 0.0 { (big_i / r * 100.0).round() / 100.0 } else { 0.0 };
            emit!("ok", dp::q(&format!("已记录 {} 次插帧额外输出采样", o), &format!("Recorded {} frame generation output samples", o)), dp::q(&format!("提交倍率 ×{}（输出 {} 帧 / 真实 {} 帧）。人物与 UI 拖影仍需结合实际画面确认。", p, big_i, r), &format!("Submission ratio ×{} ({} output / {} real frames). Character and UI ghosting need visual verification.", p, big_i, r)));
        }
        if let Some((g0, g1)) = &g {
            let req: f64 = g0.parse().unwrap_or(0.0);
            let used: f64 = g1.parse().unwrap_or(0.0);
            emit!("info", dp::q(&format!("倍率限制为 {}x", used + 1.0), &format!("Multiplier limited to {}x", used + 1.0)), dp::q(&format!("请求 {}x。RTX 40 系的 NVIDIA DLSS 帧生成最多 2 倍，3 倍以上需要 RTX 50 系。", req + 1.0), &format!("{}x was requested. NVIDIA DLSS frame generation on RTX 40 cards is limited to 2x; more needs an RTX 50 card.", req + 1.0)));
        }
        let v: Vec<&FpsRow> = rows.iter().filter(|p| p.shown.map(|s2| s2 > 0.0).unwrap_or(false)).collect();
        if v.len() >= 3 {
            let p: f64 = v.iter().map(|x| x.real).sum();
            let t: f64 = v.iter().map(|x| x.out).sum();
            let na: f64 = v.iter().map(|x| x.shown.unwrap_or(0.0)).sum();
            let b = if p > 0.0 { (na / p * 100.0).round() / 100.0 } else { 0.0 };
            if t >= p * 1.5 && na <= p * 1.15 {
                emit!("warn", dp::q("生成的帧没有显示到屏幕上", "Khung hình tạo ra chưa xuất lên màn hình"), dp::q(&format!("插件输出 {} 帧，屏幕实际显示 {} 帧，真实帧 {} 帧（显示倍率 ×{}）。体感不会变流畅；请确认 NR 开着，并在 DLSS5 面板重新打开帧生成后重启游戏。", t, na, p, b), &format!("The add-on output {} frames but the screen showed {} for {} real frames (×{}). It will not feel smoother; make sure NR is on, then turn frame generation on again and restart the game.", t, na, p, b)));
            } else if na > p * 1.5 {
                emit!("ok", dp::q(&format!("屏幕实际显示倍率 ×{}", b), &format!("Frames reaching the screen: ×{}", b)), dp::q(&format!("真实 {} 帧，显示 {} 帧，生成的帧已经上屏。", p, na), &format!("{} real frames, {} shown: generated frames reach the screen.", p, na)));
            }
        }
        let fps_vals: Vec<f64> = rows.iter().filter_map(|p| p.fps).collect();
        if let Some(med) = yh(fps_vals) {
            if rows.len() >= 3 {
                out.push(bh(med));
            }
        }
        if (o > 0 && big_i <= r) || y.map(|y2| y2 <= 1.0).unwrap_or(false) {
            emit!("warn", dp::q("插件帧生成提交倍率为 1×", "Frame generation submission ratio is 1×"), dp::q("日志中的输出帧数未超过真实帧数。请检查 NR 失败和 XeFG 警告，进入场景后重新检查。", "Logged output did not exceed real frames. Check NR failures and XeFG warnings, enter a scene and check again."));
        }
        if h || (big_q && l == Some(false) && a > 0) {
            emit!("warn", dp::q("画质增强（NR）已关闭，插件帧生成无法运行", "Plugin frame generation requires neural rendering (NR)"), en());
        } else if o == 0 && a > 0 {
            if big_q && big_m {
                emit!("warn", dp::q("插件帧生成在游戏中途打开，但没有生效", "Plugin frame generation did not start mid-game"), en());
            } else if big_q {
                emit!("warn", dp::q("插件帧生成已开启但没有生成画面", "Frame generation is on but produced no frames"), dp::q(&format!("最后阶段：{}。若长时间如此，请回传日志。", k.clone().unwrap_or_default()), &format!("Last phase: {}. Send the logs if this persists.", k.clone().unwrap_or_default())));
            }
        }
        if d && !h {
            emit!("info", dp::q("游戏中关闭过画质增强（NR）", "NR was turned off during the game"), dp::q("关闭 NR 期间帧生成会停止。", "Frame generation stops while NR is off."));
        }
        if let (Some(c2), Some(e2)) = (c, e_) {
            if c2 > 0.0 {
                if e2 > c2 * 0.5 {
                    emit!("warn", dp::q("帧生成几乎每帧都在重置", "Frame generation resets almost every frame"), dp::q(&format!("frames={} resets={}：插件可能没拿到游戏的相机数据。", c2, e2), &format!("frames={} resets={}: the add-on may not be getting camera data.", c2, e2)));
                } else {
                    emit!("ok", dp::q("帧生成重置次数正常", "Frame generation resets look normal"), dp::qi(&format!("frames={} resets={}", c2, e2)));
                }
            }
        }
    }
    if big_s > 0 {
        if big_s > u + 1 {
            emit!("warn", dp::q("按了面板快捷键，但面板多次没有显示", "The panel hotkey was pressed but the panel often did not show"), dp::q(&format!("打开指令 {} 次，真正显示 {} 次。可在「快捷键」里开启面板兼容模式，或在启动前调整插件设置。", big_s, u), &format!("{} open commands, {} shown. Turn on panel compatibility mode under Hotkeys, or adjust plugin settings before starting.", big_s, u)));
        } else {
            emit!("ok", dp::q("DLSS5 面板可以正常打开", "Bảng DLSS5 mở bình thường"), dp::q(&format!("打开 {} 次", big_s), &format!("Đã mở {} lần", big_s)));
        }
    }
    if cc {
        emit!("ok", dp::q("帧率监测插件已加载", "Đã nạp tiện ích theo dõi FPS"), dp::qi("FG stats add-on"));
    } else if has_fg_stats {
        emit!("info", dp::q("没看到帧率监测插件的加载记录", "Chưa có bản ghi nạp tiện ích theo dõi FPS"), dp::q("旧版本插件或未进入渲染。", "Tiện ích bản cũ hoặc quá trình render chưa chạy."));
    }
    if let Some(reason) = f {
        emit!("bad",
            dp::q(&format!("游戏异常退出（{}）", reason), &format!("Game thoát bất thường ({})", reason)),
            dp::q("请把日志导出发给我们。", "Hãy xuất gói nhật ký chẩn đoán để kiểm tra."));
    }
    out
}

pub fn game_fg(mode: i64, plugin: Option<&str>) -> Option<Value> {
    let plugin = plugin?;
    // An absent or malformed setting is not proof either generator is on/off.
    if !matches!(plugin, "0" | "1" | "2") {
        return None;
    }
    if plugin != "0" {
        Some(json!({"level": "warn", "title": dp::q("游戏内帧生成和插件帧生成同时开启", "Đang bật cả tạo khung hình trong game lẫn của plugin"), "detail": dp::q("游戏内置帧生成和 ReShade DLSS5 插件帧生成都开着，请关闭其中一个。", "Tạo khung hình trong game và của plugin ReShade DLSS5 đang cùng bật. Hãy tắt một trong hai.")}))
    } else {
        Some(json!({"level": "ok", "title": dp::q("正在使用游戏内置帧生成，ReShade 插件帧生成已关闭", "Đang dùng tạo khung hình trong game, plugin ReShade đang tắt"), "detail": dp::q(&format!("FGMode={}，NRFrameGen=0", mode), &format!("FGMode={}, NRFrameGen=0", mode))}))
    }
}

fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    // A UTF-8 BOM is a file prefix, not part of the first section name.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let re_sec = re(r"^\s*\[([^\]]+)\]\s*$");
    let re_kv = re(r"^\s*([^=;#]+?)\s*=(.*)$");
    let mut inside = false;
    let mut found = None;
    for line in text.split("\r\n").flat_map(|l| l.split('\n')) {
        if let Some(x) = re_sec.captures(line) {
            inside = x[1].trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(x) = re_kv.captures(line) {
            if x[1].trim().eq_ignore_ascii_case(key) {
                found = Some(x[2].trim().to_string());
            }
        }
    }
    found
}

pub fn gh(graphics_quality: Option<&str>, user_settings: Option<&str>, plugin_fg: Option<&str>) -> Vec<Value> {
    let mut out = vec![];
    if let Some(gqt) = graphics_quality {
        let mode: Option<i64> = serde_json::from_str::<Value>(gqt).ok().and_then(|v|
            v.get("FGMode").and_then(|x| x.as_i64().or_else(|| {
                // JSON 1.0 and 1 mean the same integral mode.
                let n = x.as_f64()?;
                (n.is_finite() && n.fract() == 0.0 && n.abs() <= 9007199254740991.0).then_some(n as i64)
            })));
        if let Some(m) = mode {
            if m != 0 {
                match game_fg(m, plugin_fg) {
                    Some(mut f) => {
                        f["gameFg"] = json!(true);
                        out.push(f);
                    }
                    None => out.push(json!({"level": "info", "title": dp::q("建议使用游戏内置帧生成", "Nên dùng tạo khung hình tích hợp sẵn trong game"), "detail": en()})),
                }
            }
        }
    }
    if let Some(ust) = user_settings {
        let hdr = ini_value(ust, "/Script/Engine.GameUserSettings", "bUseHDRDisplayOutput").unwrap_or_default();
        if hdr.eq_ignore_ascii_case("true") {
            out.push(json!({"level": "warn", "title": dp::q("游戏开着 HDR 输出", "Game đang xuất HDR"), "detail": dp::q("ReShade 滤镜按 SDR 画面调色，HDR 下颜色会偏。使用滤镜时建议在游戏里关闭 HDR。", "Bộ lọc ReShade chỉnh theo chuẩn SDR nên có thể lệch màu nếu bật HDR. Nên tắt HDR trong game khi dùng bộ lọc.")}));
        }
        let fps_cap: f64 = ini_value(ust, "/Script/Engine.GameUserSettings", "FrameRateLimit").unwrap_or_else(|| "0".into()).parse().unwrap_or(0.0);
        if fps_cap.is_finite() && fps_cap > 0.0 && fps_cap < 100.0 {
            let rc = fps_cap.round() as i64;
            out.push(json!({"level": "info", "title": dp::q(&format!("游戏帧率上限为 {}", rc), &format!("Game đang giới hạn FPS ở {}", rc)), "detail": dp::q("帧生成按游戏的原生帧率倍增；上限较低时插帧后的帧率也受限，可在游戏设置里调高帧率上限。", "Tạo khung hình nhân từ FPS gốc; nếu giới hạn FPS quá thấp thì FPS đầu ra cũng bị kìm lại. Hãy nâng mức giới hạn trong cài đặt game.")}));
        }
    }
    out
}

// Ordinary INI/JSON settings, not logs: require the whole UTF-8 file or treat
// its settings as unknown. A prefix can omit the effective (last) INI value.
const MAX_DIAGNOSTIC_SETTINGS_BYTES: u64 = 1024 * 1024;

fn read_if_file(p: &Path) -> Option<String> {
    use std::io::Read;
    let meta = std::fs::symlink_metadata(p).ok()?;
    if !meta.is_file() || meta.len() > MAX_DIAGNOSTIC_SETTINGS_BYTES {
        return None;
    }
    // Limit the actual read too: the file may grow after the metadata check.
    let mut text = String::new();
    std::fs::File::open(p).ok()?.take(MAX_DIAGNOSTIC_SETTINGS_BYTES + 1)
        .read_to_string(&mut text).ok()?;
    (text.len() as u64 <= MAX_DIAGNOSTIC_SETTINGS_BYTES).then_some(text)
}

fn partial_log_check(window: &[u8]) -> Value {
    use std::sync::OnceLock;
    static RECORD: OnceLock<regex::Regex> = OnceLock::new();
    let record = RECORD.get_or_init(|| regex::Regex::new(
        r"(?i)\bNR-CREATE\b.*?\bresult=(0x[0-9a-f]{1,8})(?:$|[\s,;])|\bDLSS-NR: feature created\b|\bNR-EXIT v1 event=(terminate|unexpected_exit)(?:$|[\s,;])"
    ).unwrap());
    let text = String::from_utf8_lossy(window);
    let mut last = None;
    // The first piece contains the one-byte lookbehind (a lone newline at an
    // exact boundary); the last piece may still be under construction.
    for piece in text.split_inclusive('\n').skip(1) {
        let Some(line) = piece.strip_suffix('\n') else { continue };
        for caps in record.captures_iter(line.trim_end_matches('\r')) {
            last = Some(if let Some(code) = caps.get(1) {
                format!("NR-CREATE result={}", code.as_str().to_ascii_lowercase())
            } else if let Some(exit) = caps.get(2) {
                format!("NR-EXIT event={}", exit.as_str().to_ascii_lowercase())
            } else {
                "DLSS-NR: feature created".to_owned()
            });
        }
    }
    let (zh, vi) = match last {
        Some(record) => (format!("末尾可识别的最近完整记录：{}。", record),
            format!("Bản ghi đầy đủ gần nhất nhận diện được ở cuối: {}. ", record)),
        None => ("末尾未找到可识别的完整状态记录。".to_owned(),
            "Không tìm thấy bản ghi trạng thái đầy đủ có thể nhận diện ở cuối. ".to_owned()),
    };
    json!({"level":"info","title":dp::q("日志过大：仅显示末尾记录","Nhật ký lớn: chỉ đọc phần cuối"),
        "detail": dp::q(&(zh + "未计算整场 FPS 或其他全程指标。"),
            &(vi + "Không tính FPS hay các chỉ số của toàn phiên."))})
}

pub fn vh(root: &Path) -> Value {
    let (bin_dir, _, saved_dir) = dp::ua_layout(root);
    let log_path = bin_dir.join("ReShade.log");
    let rs_ini = read_if_file(&bin_dir.join("ReShade.ini"));
    let plugin_fg: Option<String> = rs_ini.as_ref().and_then(|text| ini_value(text, "RenoDX.DLSS5", "NRFrameGen"));
    let gq = read_if_file(&saved_dir.join("LocalCache").join("GraphicsQuality.json"));
    let us = read_if_file(&saved_dir.join("Config").join("WindowsClient").join("GameUserSettings.ini"));
    let gh_checks = gh(gq.as_deref(), us.as_deref(), plugin_fg.as_deref());
    if !std::fs::symlink_metadata(&log_path).map(|m| m.is_file()).unwrap_or(false) {
        let mut checks = vec![json!({"level": "info", "title": dp::q("还没有游戏日志", "Chưa có nhật ký game"), "detail": dp::q("启动一次游戏并进入场景后，这里会显示画质插件检查结果。", "Hãy mở game vào cảnh chơi một lần; kết quả kiểm tra sẽ hiển thị tại đây.")})];
        checks.extend(gh_checks);
        return json!({"logPath": log_path.to_string_lossy().replace('/', "\\"), "checks": checks});
    }
    // Log rotation may remove the file after the existence check. Never
    // panic or analyze an empty default string as if it were the live log.
    let log = std::fs::File::open(&log_path).and_then(|mut f| {
        let metadata = f.metadata()?;
        let mtime = metadata.modified().ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64);
        let window = log_window::read(&mut f, metadata.len())?;
        Ok((window, mtime))
    });
    let (window, mtime_ms) = match log {
        Ok(result) => result,
        Err(_) => {
            let mut checks = vec![json!({"level":"info",
                "title":dp::q("无法读取游戏日志", "Không đọc được nhật ký game"),
                "detail":dp::q("目前不能判断日志中的运行状态。", "Chưa thể kết luận trạng thái từ nhật ký hiện tại.")})];
            checks.extend(gh_checks);
            return json!({"logPath":log_path.to_string_lossy().replace('/', "\\"),"checks":checks});
        }
    };
    let partial = matches!(window, log_window::Window::Tail(_));
    let lh_checks = match &window {
        log_window::Window::Full(bytes) => {
            // Preserve the full parser and its lossy UTF-8 behavior for ordinary logs.
            let has_fg_stats = std::fs::symlink_metadata(bin_dir.join("fg-stats.addon64")).map(|m| m.is_file()).unwrap_or(false);
            lh(&String::from_utf8_lossy(bytes), has_fg_stats)
        }
        // Missing history cannot establish absent startup events or whole-session FPS.
        log_window::Window::Tail(bytes) => vec![partial_log_check(bytes)],
    };
    let filtered: Vec<Value> = lh_checks
        .into_iter()
        .filter(|o| {
            let zh = o.get("title").and_then(|t| t.get("zh")).and_then(|x| x.as_str()).unwrap_or("");
            !gh_checks.iter().any(|g| {
                let gz = g.get("title").and_then(|t| t.get("zh")).and_then(|x| x.as_str()).unwrap_or("");
                gz == zh || (g.get("gameFg").and_then(|x| x.as_bool()).unwrap_or(false) && zh == "建议使用游戏内置帧生成")
            })
        })
        .collect();
    let mut checks = filtered;
    checks.extend(gh_checks);
    let mut result = json!({"logPath": log_path.to_string_lossy().replace('/', "\\"), "checks": checks});
    if partial { result["logPartial"] = json!(true); }
    if let Some(ms) = mtime_ms {
        result["time"] = json!(crate::detail::iso_format_pub((ms / 1000) as i64, (ms % 1000) as u32));
    }
    result
}

fn is_bili_script(mod_storage: &Path) -> bool {
    let stem_dir = mod_storage.join("功能 Mod").join("B服启动脚本 - LuaAppOld");
    if !std::fs::symlink_metadata(&stem_dir).is_ok() {
        return !std::fs::symlink_metadata(mod_storage.join(".sp-bili-luaappold-added")).is_ok();
    }
    let pak = stem_dir.join("Z_LuaAppOld_21474835_P.pak");
    if !std::fs::symlink_metadata(&pak).map(|m| m.is_file()).unwrap_or(false) {
        return false;
    }
    let size = std::fs::metadata(&pak).map(|m| m.len()).unwrap_or(0);
    size < 1024 * 1024 && crate::status::sha256_file(&pak) == "2ccf3e49122fa4e3104a2ae7a348385bbea1b8b15d7135f39d9a76f02122b485"
}

pub fn toolbox_diagnostics(ctx: &Ctx) -> Value {
    let game = match &ctx.game {
        Some(g) => g,
        None => return json!({"checks": []}),
    };
    let root = Path::new(&game.root);
    let e = vh(root);
    let mut i: Vec<Value> = vec![];
    let n = dp::deploy_scan(root);
    let has_content = n.get("installed").and_then(|x| x.as_bool()).unwrap_or(false)
        || n.get("paks").and_then(|x| x.as_u64()).unwrap_or(0) > 0
        || n.get("incomplete").and_then(|x| x.as_u64()).unwrap_or(0) > 0
        || n.get("hotReload").and_then(|x| x.as_bool()).unwrap_or(false)
        || n.get("otherPaks").and_then(|x| x.as_u64()).unwrap_or(0) > 0
        || n.get("errors").and_then(|x| x.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
    if has_content {
        let region_txt = dp::li_region(n.get("platform").and_then(|x| x.as_str()), n.get("region").and_then(|x| x.as_str()).unwrap_or(""));
        let res_ver = n.get("resourceVersion").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| format!(" · {}", s)).unwrap_or_default();
        let installed = n.get("installed").and_then(|x| x.as_bool()).unwrap_or(false);
        let hot_issues_len = n.get("hotIssues").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
        let missing_len = n.get("missing").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
        let errors_len = n.get("errors").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
        let incomplete = n.get("incomplete").and_then(|x| x.as_u64()).unwrap_or(0) > 0;
        let paks = n.get("paks").and_then(|x| x.as_u64()).unwrap_or(0);
        let scan_status = n.get("scanStatus").and_then(|x| x.as_str()).unwrap_or("");
        let log_time = n.get("logTime").and_then(|x| x.as_str()).filter(|s| !s.is_empty() && *s != "null");
        let cfg_folder = n.get("configuredFolder").and_then(|x| x.as_str()).map(|s| s.to_lowercase());
        let act_folder = n.get("activeFolder").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
        let folder_mismatch = cfg_folder.as_deref().map(|c| !c.is_empty() && c != act_folder).unwrap_or(false);
        let r: Option<Value> = if installed {
            if hot_issues_len > 0 {
                Some(dp::q("请退出游戏检查热加载组件。", "Hãy thoát game và kiểm tra lại thành phần nạp nóng."))
            } else if missing_len > 0 {
                Some(dp::q("加载器缺少文件，请退出游戏后通过工具箱重新启动。", "Thiếu tệp của trình nạp mod. Hãy thoát game rồi mở lại bằng ứng dụng."))
            } else if errors_len > 0 {
                Some(dp::q("部分 Mod 目录无法读取，请检查权限并导出反馈包。", "Không đọc được một số thư mục mod. Hãy kiểm tra quyền truy cập và xuất gói chẩn đoán."))
            } else if incomplete {
                Some(dp::q("发现不成套的 PAK 资源，请重新导入完整包。", "Một số bộ PAK chưa đủ tệp. Hãy nhập lại gói đầy đủ."))
            } else if paks > 0 {
                if log_time.is_some() {
                    if folder_mismatch {
                        Some(dp::q("上次游戏读取的 Mod 目录与当前部署目录不同。请重启游戏再检查。", "Phiên chơi trước đã dùng thư mục mod khác. Hãy khởi động lại game rồi kiểm tra lại."))
                    } else if scan_status == "not-recorded" {
                        Some(dp::q("加载器已初始化，但最近一次日志中没有游戏 PAK 目录的扫描记录。进入场景后再检查。若外观仍未变化，请退出游戏并导出反馈包。", "Trình tải đã khởi chạy nhưng phiên mới nhất của nó không có bản ghi quét thư mục PAK của game. Kiểm tra lại sau khi vào một cảnh. Nếu giao diện không thay đổi, hãy thoát và xuất phản hồi."))
                    } else if scan_status == "unknown" {
                        Some(dp::q("无法从最近的日志确认 PAK 扫描情况。请进入场景后再检查。", "Nhật ký mới nhất không thiết lập trạng thái quét PAK. Kiểm tra lại sau khi vào một cảnh."))
                    } else {
                        None
                    }
                } else {
                    Some(dp::q("未发现加载器日志。请核对启动器与游戏渠道，进游戏后再检查。", "Chưa có nhật ký trình nạp. Kiểm tra trình khởi chạy và bản game, sau đó vào game rồi kiểm tra lại."))
                }
            } else {
                Some(dp::q("未找到启用的 PAK，请检查角色和版本选择。", "Chưa bật PAK nào. Hãy kiểm tra nhân vật và biến thể đã chọn."))
            }
        } else {
            Some(dp::q("请先在 Mod 管理中开启「使用 Mod」。", "Bật Dùng mod trong mục quản lý mod."))
        };
        let healthy = installed && hot_issues_len == 0 && missing_len == 0 && errors_len == 0 && !incomplete && !folder_mismatch;
        let sp_state = if healthy { dp::mount_state(&n) } else { "" };
        let session_start = n.get("sessionStart").and_then(|x| x.as_u64()).unwrap_or(0);
        let c: Value = if !sp_state.is_empty() {
            dp::mount_text(&n, session_start)
        } else if let Some(rv) = r.clone() {
            rv
        } else if n.get("directoryEvent").and_then(|x| x.as_str()) == Some("listing-filtered") {
            dp::q("日志记录了 PAK 目录列表过滤，无法据此确认具体 Mod 已挂载。", "Nhật ký chỉ ghi nhận việc lọc thư mục PAK, chưa xác nhận từng mod đã nạp riêng lẻ.")
        } else {
            dp::q("已记录游戏 PAK 目录扫描。是否加载了具体 Mod 仍需在游戏内确认。", "Quá trình quét thư mục PAK của game đã được ghi lại. Xác minh các Mod riêng lẻ trong game.")
        };
        let level = if sp_state == "all" {
            "ok"
        } else if sp_state == "some" || r.is_some() {
            "warn"
        } else {
            "info"
        };
        let detail = match log_time {
            Some(lt) => {
                let ms = crate::detail::parse_iso_pub(lt).map(|(s, m)| (s * 1000 + m as i64) as u64).unwrap_or(0);
                json!({
                    "zh": format!("{} 加载器日志时间 {}", c.get("zh").and_then(|x| x.as_str()).unwrap_or(""), dp::locale_string(ms, false)),
                    "en": format!("{} Nhật ký nạp cập nhật lúc {}.", c.get("en").and_then(|x| x.as_str()).unwrap_or(""), dp::locale_string(ms, true))
                })
            }
            None => c.clone(),
        };
        i.push(json!({
            "level": level,
            "title": json!({
                "zh": format!("外观 Mod · {}{} · 已部署 {} 个 PAK", region_txt.get("zh").and_then(|x| x.as_str()).unwrap_or(""), res_ver, paks),
                "en": format!("Mod ngoại hình · {}{} · đã triển khai {} PAK", region_txt.get("en").and_then(|x| x.as_str()).unwrap_or(""), res_ver, paks)
            }),
            "detail": detail
        }));
        let bili_tip = n.get("platform").and_then(|x| x.as_str()) != Some("bilibili")
            && installed
            && paks > 0
            && !n.get("biliScriptEnabled").and_then(|x| x.as_bool()).unwrap_or(false)
            && missing_len == 0
            && hot_issues_len == 0
            && errors_len == 0
            && !incomplete
            && dp::mount_state(&n) != "all";
        if bili_tip {
            let mod_storage = ctx.user_data.join("silver").join("mod-library");
            if is_bili_script(&mod_storage) {
                i.push(json!({
                    "level": "info",
                    "action": "openBiliScript",
                    "title": dp::q("如果已启用的 Mod 在游戏中仍未生效", "Nếu mod đã bật mà vẫn chưa có tác dụng trong game"),
                    "detail": dp::q("非 B 服也可以尝试此脚本。退出游戏，在「Mod 管理 → 功能 Mod」开启「B服启动脚本 - LuaAppOld」，再点击「Mod 启动游戏」。脚本会替换游戏启动脚本，若启动异常或没有改善，请关闭它。", "Dù không chơi bản Bilibili, bạn vẫn có thể thử script LuaAppOld: thoát game, bật mục đó trong Mod → Mod chức năng rồi mở bằng Chơi với mod. Nếu lỗi hoặc không cải thiện thì tắt lại.")
                }));
            }
        }
        if n.get("hotReload").and_then(|x| x.as_bool()).unwrap_or(false) {
            let mut engine_ok = false;
            let l = n.get("engineLog").cloned().filter(|x| x.is_object());
            let events: Vec<String> = n
                .get("autoReload")
                .and_then(|a| a.get("log"))
                .and_then(|a| a.get("events"))
                .and_then(|x| x.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let d = events.iter().rfind(|h| !h.starts_with("outfit ")).cloned();
            let engine_load = n.get("engineLoad").and_then(|x| x.as_str()).unwrap_or("");
            let big_q = hot_issues_len > 0 || engine_load == "skipped" || engine_load == "failed";
            let ar_status = n.get("autoReload").and_then(|a| a.get("status")).and_then(|x| x.as_str()).unwrap_or("");
            let hot_list: Vec<String> = n.get("hotIssues").and_then(|x| x.as_array()).map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
            let m: Value = if hot_issues_len > 0 {
                json!({"zh": format!("组件异常 {}", hot_list.join("、")), "en": format!("Cần kiểm tra thành phần: {}", hot_list.join(", "))})
            } else if big_q {
                dp::q("最近记录的启动跳过了热加载组件或加载失败。请重启游戏后检查。", "Lần khởi chạy gần nhất đã bỏ qua hoặc không nạp được engine nạp nóng. Hãy khởi động lại game rồi kiểm tra.")
            } else if ar_status == "damaged" {
                dp::q("AutoReload 组件不完整或版本不匹配，请检查诊断反馈包。", "Thành phần AutoReload chưa đầy đủ hoặc lệch phiên bản. Hãy xuất gói chẩn đoán để kiểm tra.")
            } else if d.as_deref() == Some("partial") {
                dp::q("最近一次外观切换未通过验证。请在本次游戏运行中导出诊断反馈，再重启游戏。", "Lần đổi trang phục gần nhất chưa xác nhận được. Hãy xuất chẩn đoán trước khi khởi động lại game.")
            } else if d.as_deref() == Some("deferred") {
                dp::q("最近一次切换在等待目标角色。请切到该角色并停留片刻。", "Lần đổi vừa rồi đang chờ đúng nhân vật xuất hiện. Hãy chuyển sang nhân vật đó và đợi một chút.")
            } else if l.is_none() && d.as_deref() == Some("complete") {
                dp::q("AutoReload 最近一次记录显示重载流程已结束，请在游戏内确认外观。", "Nhật ký AutoReload ghi nhận chu kỳ nạp lại đã xong. Hãy kiểm tra trang phục trực tiếp trong game.")
            } else if l.is_none() && engine_load == "loaded" && session_start > 0 {
                engine_ok = true;
                json!({
                    "zh": format!("热加载引擎已在 {} 的会话中加载。该引擎不单独写日志，因此没有扫描次数。", dp::fmt_time(session_start, false)),
                    "en": format!("Engine nạp nóng đã nạp trong phiên {}. Engine này không ghi nhật ký riêng nên không có số lần quét.", dp::fmt_time(session_start, true))
                })
            } else if l.is_none() && n.get("autoReload").is_some() {
                dp::q("尚无挂载记录。请在场景中切换外观后导出反馈包。", "Chưa có bản ghi gắn mod. Hãy thử đổi trang phục trong game rồi xuất gói chẩn đoán.")
            } else if let Some(lv) = &l {
                let log_ms = lv.get("logTime").and_then(|x| x.as_str()).and_then(crate::detail::parse_iso_pub).map(|(s, ms)| (s * 1000 + ms as i64) as u64).unwrap_or(0);
                let me = lv.get("mountEvidence").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
                let rs = lv.get("reloadScans").and_then(|x| x.as_u64()).unwrap_or(0);
                let fl = lv.get("failures").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
                json!({
                    "zh": format!("引擎日志时间 {}。日志中有 {} 个 PAK 的挂载记录，{} 次扫描，{} 条异常提示。请在游戏内确认效果。", dp::locale_string(log_ms, false), me, rs, fl),
                    "en": format!("Nhật ký engine cập nhật lúc {}: {} PAK đã gắn, {} lần quét, {} cảnh báo. Hãy kiểm tra ngoại hình trong game.", dp::locale_string(log_ms, true), me, rs, fl)
                })
            } else {
                dp::q("尚无引擎日志。请进游戏后重新体检。", "Chưa có nhật ký engine. Hãy vào game rồi kiểm tra lại.")
            };
            let failures_len = l.as_ref().and_then(|lv| lv.get("failures")).and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
            let warn = big_q
                || d.as_deref() == Some("partial")
                || ar_status == "damaged"
                || (l.is_none() && d.as_deref() != Some("complete") && d.as_deref() != Some("deferred"))
                || failures_len > 0;
            let level = if engine_ok {
                "ok"
            } else if warn {
                "warn"
            } else {
                "info"
            };
            let title = if n.get("reloadMode").and_then(|x| x.as_str()) == Some("aurora-manual") {
                dp::q("外观 Mod 热加载 · 旧版部署待更新", "Mod ngoại hình trực tiếp · Cần cập nhật bản triển khai cũ")
            } else {
                dp::q("外观 Mod 热加载 · 工具箱自动重载", "Mod ngoại hình trực tiếp · Tự động nạp nóng")
            };
            i.push(json!({"level": level, "title": title, "detail": m}));
        }
        let other_paks = n.get("otherPaks").and_then(|x| x.as_u64()).unwrap_or(0);
        if other_paks > 0 {
            i.push(json!({
                "level": "warn",
                "title": dp::q("检测到另一目录的 PAK", "Có tệp PAK ở thư mục khác"),
                "detail": dp::q(&format!("当前部署目录外还有 {} 个 PAK。请检查是否有其他管理器的部署。", other_paks), &format!("Phát hiện {} tệp PAK nằm ngoài thư mục mod đang dùng. Hãy kiểm tra xem có trình quản lý mod khác không.", other_paks))
            }));
        }
    }
    let (bin_dir, _, _) = dp::ua_layout(root);
    let s = crate::status::dlss5_status(&bin_dir);
    if s == "interrupted" {
        i.push(json!({"level": "bad", "title": dp::q("上次安装被中断", "Lần cài đặt trước bị gián đoạn"), "detail": dp::q("请在「恢复与卸载」里点「回滚中断的安装」。", "Hãy chọn «Hoàn tác lần cài bị gián đoạn» trong mục Khôi phục.")}));
    }
    let other_dll = ["dxgi.dll", "d3d12.dll"].iter().find(|o| std::fs::symlink_metadata(bin_dir.join(o)).map(|m| m.is_file()).unwrap_or(false));
    if s == "none" {
        if let Some(a) = other_dll {
            i.push(json!({"level": "warn", "title": dp::q(&format!("游戏目录里有别的 {}", a), &format!("Phát hiện một tệp {} khác trong thư mục game", a)), "detail": dp::q("这可能是其他 ReShade 或叠加工具。安装时会先备份它，恢复时放回。", "Tệp này có thể thuộc bản ReShade khác hoặc một lớp phủ. Ứng dụng sẽ sao lưu tệp trước khi cài và trả về bản gốc khi bạn chọn Khôi phục.")}));
        }
    }
    let mut result = e.clone();
    let mut checks = i;
    if let Some(ec) = e.get("checks").and_then(|x| x.as_array()) {
        checks.extend(ec.iter().cloned());
    }
    if let Some(obj) = result.as_object_mut() {
        obj.insert("checks".into(), json!(checks));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mode: i64, plugin: Option<&str>) -> Vec<Value> {
        let gq = serde_json::json!({"FGMode": mode}).to_string();
        gh(Some(&gq), None, plugin)
    }

    #[test]
    fn fg_mode_matrix() {
        let r = run(2, Some("0"));
        assert_eq!(r[0].get("level").and_then(|x| x.as_str()), Some("ok"));
        assert_eq!(r[0].get("detail").and_then(|d| d.get("en")).and_then(|x| x.as_str()), Some("FGMode=2, NRFrameGen=0"));
        assert_eq!(run(2, Some("1"))[0].get("level").and_then(|x| x.as_str()), Some("warn"));
        assert_eq!(run(2, None)[0].get("level").and_then(|x| x.as_str()), Some("info"));
        assert_eq!(run(0, Some("0")).len(), 0);
        assert_eq!(run(0, Some("2")).len(), 0);
    }

    #[test]
    fn fps_stats_advice_gated_on_addon() {
        let log = "";
        let without = lh(log, false);
        let with = lh(log, true);
        let has_advice = |v: &Vec<Value>| v.iter().any(|c| c.get("title").and_then(|t| t.get("zh")).and_then(|x| x.as_str()) == Some("没看到帧率监测插件的加载记录"));
        assert!(!has_advice(&without), "FPS stats advice only when fg-stats.addon64 is installed");
        assert!(has_advice(&with));
    }

    #[test]
    fn nr_creation_failure_detected() {
        let log = "[DLSS5 NR] NR-CREATE result=0xbad00001 code=NVSDK_NGX_Result_FAIL_UnableToInitializeFeature";
        let checks = nh(log);
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].get("level").and_then(|x| x.as_str()), Some("bad"));
    }

    #[test]
    fn fps_median() {
        assert_eq!(yh(vec![50.0, 60.0, 70.0]), Some(60.0));
        assert_eq!(yh(vec![50.0, 70.0]), Some(60.0));
        assert_eq!(yh(vec![]), None);
    }

    #[test]
    fn bom_user_settings_keep_hdr_and_cap_evidence() {
        let ini = "[/Script/Engine.GameUserSettings]\r\nbUseHDRDisplayOutput=True\r\nFrameRateLimit=45\r\n";
        let plain = gh(None, Some(ini), None);
        assert_eq!(plain.len(), 2);
        assert_eq!(gh(None, Some(&format!("\u{feff}{ini}")), None), plain);
    }

    #[test]
    fn bom_plugin_ini_reports_same_generator_state_as_plain() {
        let ini = "[RenoDX.DLSS5]\r\nNRFrameGen=1\r\n[Other]\r\nNRFrameGen=0\r\n";
        let panel = |text: &str| {
            let value = ini_value(text, "RenoDX.DLSS5", "NRFrameGen");
            gh(Some(r#"{"FGMode":1}"#), None, value.as_deref())
        };
        let plain = panel(ini);
        assert_eq!(plain[0]["level"], "warn");
        assert_eq!(panel(&format!("\u{feff}{ini}")), plain);
    }

    #[test]
    fn bom_is_only_a_file_prefix_and_last_setting_still_wins() {
        let sec = "RenoDX.DLSS5";
        let key = "NRFrameGen";
        assert_eq!(ini_value(";\n\u{feff}[RenoDX.DLSS5]\nNRFrameGen=1", sec, key), None);
        assert_eq!(ini_value("  \u{feff}[RenoDX.DLSS5]\nNRFrameGen=1", sec, key), None);
        assert_eq!(ini_value("\u{feff}", sec, key), None);
        assert_eq!(ini_value("\u{feff}\u{feff}[RenoDX.DLSS5]\nNRFrameGen=1", sec, key), None);
        assert_eq!(ini_value("\u{feff}[RenoDX.DLSS5]\nNRFrameGen=0\nNRFrameGen=2", sec, key).as_deref(), Some("2"));
    }
}
