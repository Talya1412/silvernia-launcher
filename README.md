<div align="center">

<img src="assets/banner.svg" alt="Silvernia Launcher" width="100%" />

<br/>

[![Release](https://img.shields.io/github/v/release/Talya1412/silvernia-launcher?label=Release&color=D8B36A&style=for-the-badge)](https://github.com/Talya1412/silvernia-launcher/releases/latest)
[![Rust](https://img.shields.io/badge/Core%20%26%20CLI-Rust-DEA584?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Languages](https://img.shields.io/badge/UI-EN%20%7C%20VI%20%7C%20%E4%B8%AD%E6%96%87-5A4628?style=for-the-badge)](#đa-ngôn-ngữ--giao-diện)
[![Platform](https://img.shields.io/badge/Windows-x64-0078D6?style=for-the-badge&logo=windows&logoColor=white)](#cài-đặt-nhanh)
[![License](https://img.shields.io/badge/License-MIT--NC-D8B36A?style=for-the-badge)](LICENSE)

**Unified launcher, mod manager, ReShade 6.8 / MFG 6× hub & AI-agent-ready CLI for *Silver Palace*.**
*Single portable EXE (`SilverniaLauncher-1.7.6.8.exe`) — versioned as `<upstream>.<silvernia>` (`1.7.6` → `1.7.6.8`).*

[Tải bản mới nhất](https://github.com/Talya1412/silvernia-launcher/releases/latest) · [Tính năng](#tính-năng-nổi-bật) · [Agent CLI & MCP](#agent-cli--mcp-server) · [Phím tắt](#phím-tắt-an-toàn) · [Biên dịch](#biên-dịch-từ-mã-nguồn)

</div>

---

## Tính năng nổi bật

| Hạng mục | Chi tiết |
| --- | --- |
| **Giao diện Liquid Glass đa ngôn ngữ** | Chủ đề obsidian-gold Apple-style Liquid Glass, chế độ **Zen** ẩn toàn bộ giao diện để ngắm hình nền, dropdown chuyển **English (mặc định) / Tiếng Việt / 简体中文** tự nhận diện ngôn ngữ Windows, kèm nút **★ tặng sao GitHub 1 chạm** ngay góc phải trên. |
| **Auto-Update GitHub Releases** | Kiểm tra & tải trực tiếp từ `Talya1412/silvernia-launcher` (chỉ HTTPS allowlist, giới hạn 10–500 MB, kiểm tra PE `MZ` & SHA-256), kèm bộ render **Markdown release notes tự dịch** theo ngôn ngữ ứng dụng. |
| **Auto-Repair v2 (12 kiểm tra) & Bảo mật** | Tự sửa có sao lưu xoay vòng (`config.lastgood.json` + 5 bản `backups/`), phục hồi cấu hình bị reset khi mở app, kiểm tra DLL bảo vệ / `DLSS5 & MFG` / `ReShade.ini` / `Engine.ini` / `~mods` + `AuroraMods` + `SpLocalContent` / JSON / DPAPI / `silvernia://` / dung lượng ổ đĩa. Hỗ trợ **Dry-Run**, **Sửa từng dòng**, **Xuất JSON** và **Lịch sử sửa**. Mã hóa API key bằng **Windows DPAPI**, **CSP Strict**, **Sandbox**. |
| **Tự dò game đa nguồn (Smart Detect)** | Quét có chấm điểm qua: tiến trình đang chạy, cấu hình & backup (`config.lastgood.json`, `SilverPalaceManager`, `SilverPalaceViTools`), Registry Uninstall (`HKLM`/`WOW6432`/`HKCU`), `MuiCache`, Steam Registry + `libraryfolders.vdf`, Epic manifests và toàn bộ ổ đĩa `A:`–`Z:`. |
| **Agent Bridge + CLI & MCP Server** | Cầu nối nội bộ **`127.0.0.1` (Bearer token 256-bit, chống DNS rebinding, không CORS)** đi kèm **`silvernia-cli.exe`** native Rust hỗ trợ `--json` và **MCP stdio JSON-RPC 2.0** (7 tools) cho AI Agents. |
| **Đồ họa & FPS OSD thật (ReShade 6.8)** | **MFG 6× + Bỏ giới hạn VRAM** (`dlss5-nr.addon64`, `renodx-mfgunlock.addon64`), **UE5 FastBoot**, **Ray Tracing**, và bảng chỉnh **FPS OSD** ghi thẳng vào `ReShade.ini [OVERLAY] / [STYLE] / [INPUT]` (có xem trước trực tiếp). |
| **Rust FastLaunch v2** | Lõi Win32/COM ([src/fast_launch.rs](src/fast_launch.rs)): dọn ghost process, tự bấm `Start Game`, nâng ưu tiên CPU, gỡ deadlock Detours và vào thẳng thế giới 3D. |
| **Kho Mod đa nguồn & Tiện ích VN** | Tổng hợp **Modulus + GameBanana + Nexus Mods**, tải 1 chạm (`silvernia://`), dịch thông minh (tùy chọn **Gemini 2.5 Flash Lite**), hàng đợi mod trong game, quét xung đột `.utoc`/`.pak`, **SilverPalaceTools** (Việt hóa / Ẩn UID / Font native) và **Wiki Việt Nam** (Live Map 5.263 điểm). |

---

## Kiến trúc

```mermaid
flowchart LR
  User["User (GUI)"] --> App["SilverniaLauncher.exe\n(Electron · Liquid Glass · Sandbox)"]
  App -->|"127.0.0.1 + 256-bit Bearer"| Bridge["Agent Bridge"]
  Agent["AI Agent\n(Antigravity / Claude / Cursor)"] -->|"MCP stdio / --json"| CLI["silvernia-cli.exe\n(Rust Native CLI & MCP)"]
  CLI --> Bridge
  CLI --> Core["Game & Configs\n(ReShade.ini · config.lastgood.json)"]
  App --> Helper["sp-helper.exe\n(FastLaunch v2 · Patchers · SFX)"]
  Helper --> Game["Silver Palace\n(UE5.4 · DLSS5 · MFG 6× · Mods)"]
```

---

## Cài đặt nhanh

1. Thoát **Silver Palace** hoàn toàn.
2. Tải **`SilverniaLauncher-1.7.6.8.exe`** (và tùy chọn **`silvernia-cli.exe`**) từ [**GitHub Releases**](https://github.com/Talya1412/silvernia-launcher/releases/latest).
3. Chạy trực tiếp `SilverniaLauncher-1.7.6.8.exe`:
   - Lần đầu giải nén đa luồng `zstd` vào `%LOCALAPPDATA%\SilverniaLauncher-Cache\`.
   - Cấu hình, bản sao lưu và phiên web lưu an toàn tại `%APPDATA%\SilverPalaceToolbox\`.
4. Ở trang **Play / Chơi**, nhấn **Detect / Tự tìm** để nhận diện thư mục game tự động.

---

## Agent CLI & MCP Server

Kết nối bất kỳ AI Agent nào (Antigravity, Claude Desktop, Cursor, Codex…) qua cấu hình MCP stdio:

```json
{
  "mcpServers": {
    "silvernia-launcher": {
      "command": "C:\\path\\to\\silvernia-cli.exe",
      "args": ["mcp"]
    }
  }
}
```

| Lệnh CLI | Mô tả |
| --- | --- |
| `silvernia-cli status --json` | Trạng thái launcher, game, DLSS5/MFG/ViMod, bảo mật & bridge |
| `silvernia-cli detect --json` | Tự dò thư mục game đa nguồn (`A:`–`Z:`, Steam, Epic, Registry…) |
| `silvernia-cli doctor` | Chẩn đoán 10–12 điểm (exit code `0` sạch, `2` có cảnh báo) |
| `silvernia-cli repair [--fix <id>] [--dry-run] --json` | Tự sửa lỗi có sao lưu dự phòng |
| `silvernia-cli config <get\|backup\|restore> --json` | Quản lý & khôi phục `silver/config.json` |
| `silvernia-cli mods list --json` | Liệt kê mod Workshop & số `.pak` |
| `silvernia-cli graphics <get\|set> --json` | Đọc / chỉnh DLSS5 NR, MFG 6× & FPS OSD |
| `silvernia-cli bridge <status\|health\|doctor\|mods\|navigate\|toast>` | Gọi trực tiếp GUI đang chạy qua `127.0.0.1` |

---

## Phím tắt an toàn

Đã tách toàn bộ khỏi phím mặc định của **Silver Palace** (`F1`–`F6`, `Alt+WASD`) và mod tủ đồ (`F7` / `` ` ``):

| Phím tắt | Chức năng |
| --- | --- |
| `Home` / `Alt + Home` | Bảng **DLSS 5 NR** / bảng **MFG 6× Unlock** |
| `Shift + Home` | Menu **ReShade** gốc |
| `End` | Bật / tắt nhanh DLSS 5 NR *(không dùng `Insert` hay `F6`)* |
| `Ctrl + F10` | Bật / tắt hiển thị **FPS OSD** ReShade 6.8 |
| `Ctrl + [` / `Ctrl + ]` | Chuyển bộ lọc màu tiếp / trước |
| `Alt + O` | Bảng phủ Mod nhanh (Mod Overlay) |
| `F12` / `F10` | Nạp nóng Mod: tạm tắt/bật lại / ép nạp lại |
| `F9` / `F8` / `F11` | FreeCam / Anti-Dither / Khóa góc nhìn |
| `Ctrl + Shift + F10` | Quét & nạp runtime `.pak` qua `sp_pak_mount.asi` v1.3 |

---

## Cấu trúc mã nguồn

```text
silvernia-launcher/
├── assets/
│   ├── banner.svg             # Banner vector Obsidian-Gold cho README
│   └── icon.ico               # Biểu tượng ứng dụng
├── src/                       # Lõi Rust native (sp-helper, sp-sfx-stub, silvernia-cli)
│   ├── cli_main.rs            # Agent CLI & MCP stdio JSON-RPC 2.0 server
│   ├── helper_main.rs         # FastLaunch, patchers, pack-sfx & extract-sfx offline
│   ├── sfx_stub.rs            # Win32 zstd single-EXE bootstrapper
│   ├── detect.rs              # Smart game detector (Registry, Steam, Epic, A-Z)
│   ├── fast_launch.rs         # FastLaunch v2 (UIA/GDI/SendInput + Ghost Watchdog)
│   ├── sp_pak_mount.rs        # Module Everlight ASI v1.3
│   ├── workshop.rs            # Tải/dịch/cập nhật GameBanana & Nexus
│   ├── viet_hoa.rs            # Việt hóa, Ẩn UID & Font native
│   ├── patchers.rs            # Bộ vá VRAM thuần Rust
│   └── config.rs              # Đọc/ghi ReShade.ini & Ray Tracing an toàn
├── toolbox/                   # Pipeline vá Electron ASAR (xem toolbox/README.md)
├── configs/                   # Mẫu MFGAdaUnlock.ini & ReShade snippet
├── patchers/                  # Script Python tham chiếu vá VRAM
├── Cargo.toml                 # Workspace Rust (3 binaries)
├── SHA256SUMS.txt             # SHA-256 của các tệp runtime
└── LICENSE                    # Giấy phép MIT-NC
```

---

## Biên dịch từ mã nguồn

```powershell
# 1. Test & build 3 binary Rust (GNU toolchain)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo test --target x86_64-pc-windows-gnu --bin silvernia-cli
cargo build --release --target x86_64-pc-windows-gnu --bin sp-helper --bin sp-sfx-stub --bin silvernia-cli

# 2. Giải nén baseline offline (KHÔNG chạm %APPDATA% thật)
target\x86_64-pc-windows-gnu\release\sp-helper.exe extract-sfx `
  --exe SilverniaLauncher-1.7.6.3.exe --out-dir build_base

# 3. Vá, kiểm thử AST/E2E & đóng gói ASAR (xem toolbox/README.md)
python toolbox\mfg6x.py
python toolbox\pack.py
node toolbox\testmfg.cjs

# 4. Đóng gói single-EXE portable
target\x86_64-pc-windows-gnu\release\sp-helper.exe pack-sfx `
  --stub target\x86_64-pc-windows-gnu\release\sp-sfx-stub.exe `
  --dir sfx_stage --out SilverniaLauncher-1.7.6.8.exe --level 19
```

---

## Ghi công & Giấy phép

- **Upstream base**: [modulus-dot/silverpalace-toolbox](https://github.com/modulus-dot/silverpalace-toolbox) · **MFG Unlock**: [mavismmg/MFGAdaUnlock-RenoDx](https://github.com/mavismmg/MFGAdaUnlock-RenoDx) (MIT)
- **Tài nguyên Việt Nam**: [SilverPalaceTools](https://silverpalacetools.com/vi) · [Silver Palace Wiki Việt Nam](https://silverpalacewikivietnam.com/)
- **Đồ họa**: ReShade (BSD 3-Clause) · NVIDIA Streamline & DLSS

Phát hành theo **[MIT-NC (Non-Commercial)](LICENSE)** bởi `Talya1412`. Dự án cộng đồng không chính thức, độc lập với nhà phát triển game. Mọi thao tác sửa tệp đều tự động sao lưu trước khi ghi.
