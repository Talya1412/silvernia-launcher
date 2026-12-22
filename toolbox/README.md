# Silvernia Launcher — Electron Patch Pipeline (`toolbox/`)

Bộ module vá idempotent, kiểm thử và đóng gói `resources/app.asar` cho **Silvernia Launcher v1.7.6.8**.

| Module | Vai trò |
| --- | --- |
| `mfg6x.py` | Điểm vào chính: điều phối toàn bộ patch `preload`, `main`, `renderer` (MFG 6×, Ray Tracing, FastLaunch v2, Multi-Source Workshop, SpLocalContent, Webview). |
| `aurora_suite.py` | Quản lý mod hàng loạt, ghi chú/đổi tên, quản lý ảnh chụp, snapshots sao lưu nhanh, launch args & proxy DLL dự phòng. |
| `ux_polish.py` | Bộ dịch đa ngôn ngữ (`auto`/`en`/`zh`/`vi`, ưu tiên Gemini 2.5 Flash Lite nếu có key), hướng dẫn phím an toàn & cảnh báo xung đột phím. |
| `fps_osd.py` | Bảng chỉnh **FPS OSD** ReShade 6.8.0 thật (`[OVERLAY]` / `[STYLE]` / `[INPUT]`) có xem trước trực tiếp. |
| `workshop_ux.py` | Bộ chọn nhân vật có tìm kiếm & mở rộng, tải danh sách mod không khựng (progressive render). |
| `security_hardening.py` | Mã hóa DPAPI (`safeStorage`) cho API key, allowlist Launch Args, path traversal guard, `allowRunningInsecureContent: false`. |
| `auto_repair.py` | **Auto-Repair v2** (12 kiểm tra thật, rolling backup `config.lastgood.json`, phục hồi khi khởi động, dry-run, sửa từng dòng, xuất JSON, lịch sử JSONL). |
| `agent_bridge.py` | Cầu nối loopback `127.0.0.1` + Bearer token 256-bit cho `silvernia-cli.exe` / MCP. |
| `smart_detect.py` | Tự dò thư mục game đa nguồn (process, backup, Registry, `MuiCache`, Steam, Epic, `A:`–`Z:`). |
| `github_star.py` | Nút ★ tặng sao GitHub 1 chạm trên TitleBar + popup cảm ơn Liquid Glass. |
| `auto_updater.py` | Auto-update GitHub Releases (`Talya1412/silvernia-launcher`) + `SilverniaReleaseNotes` Markdown tự dịch. |
| `vfx_engine.py` | Hiệu ứng nền obsidian-gold GPU-composited. |
| `polish_vi.py` / `polish_vi_extra.py` | Tinh chỉnh câu chữ tiếng Việt tự nhiên. |
| `i18n_multi.py` / `i18n_en.json` | Đa ngôn ngữ **English (mặc định) / Tiếng Việt / 简体中文** + dropdown Liquid Glass + gia cố `od.load()`/`od.save()`. |
| `pack.py` | Đóng gói lại `resources/app.asar`, nhúng CSS Liquid Glass + CSP Strict và xác minh SHA-256. |
| `testmfg.cjs` | Kiểm thử AST + round-trip `ReShade.ini` + MFG 6× + FastBoot + conflict scanner + tất cả module Silvernia. |

## Quy trình build an toàn (offline)

```powershell
# Luôn giải nén baseline offline bằng sp-helper (KHÔNG chạy exe cũ vào %APPDATA% thật)
sp-helper.exe extract-sfx --exe SilverniaLauncher-1.7.6.3.exe --out-dir build_base
python mfg6x.py
node --check localized-preload.cjs
node --check localized-index.cjs
python pack.py
node testmfg.cjs
```
