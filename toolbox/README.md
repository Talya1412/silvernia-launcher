# Silvernia Launcher — Electron Patch & Packaging Pipeline

Thư mục này chứa 3 công cụ cốt lõi để vá, kiểm thử và đóng gói lớp giao diện Electron (`resources/app.asar`) của **Silvernia Launcher v1.7.5**:

| Tệp | Chức năng |
| --- | --- |
| `mfg6x.py` | Vá idempotent 3 bundle (`preload`, `main`, `renderer`): MFG 6× + VRAM Bypass, Low-Latency, UE5 FastBoot, Rust FastLaunch v2, Multi-Source Workshop, hàng đợi mod khi đang chơi, quét xung đột `.utoc`/`.pak`, tích hợp Việt hóa/UID/Font, và nhúng `<webview>` an toàn cho **SilverPalaceTools** + **Wiki Việt Nam** (kèm hỗ trợ Live Map Position). |
| `testmfg.cjs` | Bộ kiểm thử Node.js (Acorn AST check cho cả 3 bundle, round-trip `ReShade.ini`, test end-to-end MFG 6× / UE5 FastBoot / Overlay gốc / xung đột `.utoc` / Extra Mods / `sp_pak_mount.asi` / webview allowlist). |
| `pack.py` | Đóng gói lại `resources/app.asar` độc lập (kèm CSS giao diện & CSP sạch) và xác minh SHA-256 toàn bộ mục bên trong. |

## Quy trình chạy (trong thư mục work `v175`)

```powershell
python mfg6x.py
python mfg6x.py   # kiểm tra idempotency lần 2
node testmfg.cjs
python pack.py
```
