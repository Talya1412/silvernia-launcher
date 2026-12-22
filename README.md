<div align="center">

# Silvernia Launcher

**Trình khởi chạy, quản lý Mod & trung tâm tiện ích Tiếng Việt toàn diện cho Silver Palace**

[![Release](https://img.shields.io/github/v/release/Talya1412/silvernia-launcher?label=Silvernia&color=D8B36A&style=for-the-badge)](https://github.com/Talya1412/silvernia-launcher/releases/latest)
[![Rust](https://img.shields.io/badge/Core%20%26%20SFX-Rust-DEA584?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Platform](https://img.shields.io/badge/Windows-x64-0078D6?style=for-the-badge&logo=windows&logoColor=white)](#cài-đặt-nhanh)
[![License](https://img.shields.io/badge/License-MIT--NC-D8B36A?style=for-the-badge)](LICENSE)

*File đơn di động `SilverniaLauncher-1.7.6.6.exe` — đánh số theo chuẩn `<bản gốc>.<bản Silvernia>` (vd: gốc `1.7.6` → `1.7.6.1`, `1.7.6.2`, `1.7.6.3`, `1.7.6.4`, `1.7.6.5`, `1.7.6.6`…), không cần giải nén thủ công hay cài Python/PowerShell.*

</div>

---

## Tính năng nổi bật

| Nhóm | Chi tiết |
| --- | --- |
| **SilverPalaceTools tích hợp** | Toàn bộ [silverpalacetools.com/vi](https://silverpalacetools.com/vi) chạy trực tiếp trong launcher (giữ phiên đăng nhập & trạng thái khi chuyển tab): Bản đồ, Gacha Tracker, Thống kê toàn cầu/sở hữu, Tier List, Nhân vật, Đội hình, Pull Plan, Planner nâng cấp, Event Planner, Build Card, Tính lượt quay, Quay thử, Dữ liệu game, Giftcode + **cài Việt hóa / Ẩn UID / Font chữ tích hợp native**. |
| **Wiki Việt Nam tích hợp** | Toàn bộ [silverpalacewikivietnam.com](https://silverpalacewikivietnam.com/) chạy trực tiếp trong launcher: **Bản đồ tương tác 5.263 điểm (hỗ trợ sẵn Vị trí trực tiếp — tự chọn cửa sổ game Silver Palace)**, **Lời giải 27 vụ án**, Cốt truyện, Hồ sơ Silvernia, 18 Lệnh truy nã, Tracker Gacha, Tier List, Đội hình, Build, Tra UID, Giftcode, Hilbert's Hotel, Scarlet Gambit… |
| **MFG 6× + Bỏ giới hạn VRAM** | Cài/sao lưu/khôi phục 1 chạm cho **Streamline 2.14.16**, **DLSS / DLSS-G 310.9.16** cùng 2 bản vá VRAM cho GPU 8 GB (`dlss5-nr.addon64` + `renodx-mfgunlock.addon64`). Giữ nguyên **2 giao diện gốc đẹp & chỉnh trực tiếp** (`Home` = DLSS 5 NR, `Alt+Home` = MFG 6×), chỉ 1 thanh FPS duy nhất. |
| **Vào game siêu nhanh (Rust FastLaunch v2)** | Lõi Win32/COM Rust thuần ([src/fast_launch.rs](src/fast_launch.rs)): tự dọn tiến trình treo không cửa sổ (*ghost process*) trước khi chạy & sau khi thoát game, nhận diện Launcher đang thu nhỏ, tự bấm Start Game, nâng ưu tiên CPU (`AboveNormal`) + thu nhỏ Launcher ngay khi game spawn, tự gỡ deadlock Detours và tự bấm `CLICK TO START` thẳng vào thế giới 3D. |
| **UE5 FastBoot & Giảm độ trễ tối đa** | Bật/tắt 1 chạm `Engine.ini` FastBoot (`AsyncLoadingThread`, `ShaderPipelineCache.StartupMode=3`, tăng tốc streaming) cùng chế độ Giảm độ trễ (Reflex On+Boost, VRR Headroom, DXGI Waitable `MaxFrameLatency=1`, DLSS5 NR 1 Pass) và nút bật/tắt **Ray Tracing**. |
| **Kho Mod đa nguồn & Quản lý nâng cao** | Tổng hợp **Modulus + GameBanana + Nexus Mods**, tự dịch tiếng Việt có cache, tải/cài/bật/tắt/gỡ/cập nhật 1 chạm, **Hàng đợi Mod khi đang trong game**, độ ưu tiên `_P`, quét xung đột tệp `.utoc`/`.pak` thật, nạp mod runtime `sp_pak_mount.asi` v1.3 (`Ctrl+Shift+F10`), và quản lý mod **ASI / Lua / DLL / INI / Công cụ chạy ngoài**. |

---

## Cài đặt nhanh

1. Đóng game **Silver Palace** hoàn toàn.
2. Tải **`SilverniaLauncher-1.7.6.6.exe`** từ [**GitHub Releases**](https://github.com/Talya1412/silvernia-launcher/releases/latest) và chạy trực tiếp ở bất kỳ đâu:
   - Lần đầu tự giải nén bằng zstd đa luồng vào `%LOCALAPPDATA%\SilverniaLauncher-Cache\` (~1.5 giây).
   - Các lần sau khởi chạy trực tiếp từ cache trong **< 3 ms**.
   - Dữ liệu cấu hình, gói GPU, danh sách mod và phiên đăng nhập web được giữ an toàn trong `%APPDATA%\SilverPalaceToolbox\`.
3. Ở tab **Chơi**, bấm **Tự tìm** để chọn thư mục Silver Palace, giữ bật **Vào game siêu nhanh** + **Tăng tốc nạp UE5**, rồi nhấn **Chơi Silver Palace**.

---

## Phím tắt trong game

Đã rà soát toàn bộ để **không trùng phím mặc định của Silver Palace** (`F1` Sự kiện, `F2` Lịch trình, `F3` Khải thị, `F4` Menu phụ, `F5` Cửa hàng, `F6` Chế độ chụp ảnh, `Alt` + `WASD`) và **không trùng phím menu tủ đồ của các mod Workshop** (`F7` / `` ` ``).

| Phím tắt | Chức năng |
| --- | --- |
| `Home` | Mở / đóng bảng **DLSS 5 Neural Rendering** (giao diện gốc, chỉnh trực tiếp) |
| `Alt + Home` | Mở / đóng bảng **MFG 6× Unlock** (giao diện gốc, chỉnh trực tiếp) |
| `Shift + Home` | Mở / đóng menu ReShade gốc (chỉnh bộ lọc) |
| `End` | Bật / tắt nhanh DLSS 5 Neural Rendering *(đã dời từ `F6` / `Insert` để tránh đụng Photo Mode và phím `Insert`)* |
| `Ctrl + [` / `Ctrl + ]` | Chuyển nhanh bộ lọc màu ReShade |
| `F9` / `F8` / `F11` | FreeCam / Chống mờ (Anti-Dither) / Khóa góc nhìn |
| `Alt + O` | Mở / đóng bảng phủ Mod nhanh (Mod Overlay) *(đã dời từ `Alt+W` tránh đụng `Alt` + đi tới)* |
| `F12` / `F10` | Hot reload Mod: bật/tắt tạm toàn bộ mod / ép nạp nóng lại *(giữ trống `F7` cho menu tủ đồ)* |
| `Ctrl + Shift + F10` | Quét & nạp nóng các mod `.pak` mới qua `sp_pak_mount.asi` v1.3 (khi tắt HotReload) |
| `F1`–`F6` | *(Giữ nguyên cho game Silver Palace)* |
| `F7` / `` ` `` | *(Giữ nguyên cho menu tủ đồ trong mod: BenthamMenu, MuninMenu, Gratia…)* |

---

## Cấu trúc mã nguồn

```text
silvernia-launcher/
├── Cargo.toml                 # Workspace Rust (sp-helper + sp-sfx-stub)
├── build.rs                   # Nhúng assets/icon.ico vào binary Windows
├── assets/
│   └── icon.ico               # Biểu tượng Silvernia Launcher
├── src/
│   ├── helper_main.rs         # CLI Rust cốt lõi & bộ đóng gói zstd SFX
│   ├── sfx_stub.rs            # Bootstrapper Win32 zstd single-EXE có cache
│   ├── fast_launch.rs         # FastLaunch v2 (UIA/GDI/SendInput + Ghost Watchdog)
│   ├── sp_pak_mount.rs        # Module Everlight ASI v1.3 nạp IoStore/PAK runtime
│   ├── workshop.rs            # Tải/dịch/cập nhật kho mod GameBanana & Nexus
│   ├── viet_hoa.rs            # Tích hợp Việt hóa, Ẩn UID & Font từ SilverPalaceTools
│   ├── patchers.rs            # Bộ vá VRAM thuần Rust (DLSS5 NR & MFG Unlock)
│   ├── config.rs              # Bộ đọc/ghi ReShade.ini & Ray Tracing an toàn
│   └── detect.rs              # Tự dò thư mục game & tiến trình Win32
├── configs/                   # Cấu hình tham chiếu MFGAdaUnlock.ini & ReShade
├── patchers/                  # Script Python tham chiếu vá VRAM (--verify / --restore)
├── toolbox/                   # Script vá UI Electron, kiểm thử AST/E2E & đóng gói ASAR
└── SHA256SUMS.txt             # Bảng mã băm SHA-256 cho các tệp nhị phân đi kèm
```

---

## Biên dịch & kiểm thử từ mã nguồn

```powershell
# 1. Chạy unit test Rust
cargo test --bin sp-helper

# 2. Biên dịch sp-helper.exe & sp-sfx-stub.exe (Windows GNU toolchain)
cargo build --release --bin sp-helper --bin sp-sfx-stub

# 3. Biên dịch module Everlight nạp mod runtime (sp_pak_mount.asi)
rustc --edition 2021 --crate-type cdylib --target x86_64-pc-windows-gnu `
  -C opt-level=s -C panic=abort -C lto=thin -C strip=symbols `
  -o sp_pak_mount.asi src\sp_pak_mount.rs

# 4. Vá & kiểm thử lớp giao diện Electron (xem toolbox/README.md)
python toolbox\mfg6x.py
node toolbox\testmfg.cjs
python toolbox\pack.py

# 5. Đóng gói thành 1 file .exe di động duy nhất
target\release\sp-helper.exe pack-sfx `
  --stub target\release\sp-sfx-stub.exe `
  --dir path\to\SilverPalace-VI-1.7.6 `
  --out SilverniaLauncher-1.7.6.6.exe `
  --level 19
```

---

## Nguồn tham khảo & Ghi công

- **Nền tảng gốc**: [modulus-dot/silverpalace-toolbox](https://github.com/modulus-dot/silverpalace-toolbox)
- **MFG Unlock (MFGAdaUnlock-RenoDx)**: [mavismmg/MFGAdaUnlock-RenoDx](https://github.com/mavismmg/MFGAdaUnlock-RenoDx) (MIT)
- **SilverPalaceTools (Tiếng Việt & Việt hóa)**: [silverpalacetools.com/vi](https://silverpalacetools.com/vi)
- **Silver Palace Wiki Việt Nam**: [silverpalacewikivietnam.com](https://silverpalacewikivietnam.com/)
- **ReShade**: crosire (BSD 3-Clause) · **NVIDIA Streamline & DLSS**: NVIDIA Corporation

## Giấy phép

Phát hành theo **[MIT-NC (MIT License with Non-Commercial Clause)](LICENSE)** — miễn phí sử dụng, chỉnh sửa và chia sẻ cho mục đích **cá nhân, học tập, nghiên cứu và cộng đồng phi thương mại**. Nghiêm cấm bán, thu phí hoặc sử dụng thương mại khi chưa có sự cho phép bằng văn bản của tác giả (`Talya1412`). Các thành phần bên thứ ba giữ nguyên giấy phép gốc của tác giả tương ứng.

> Dự án cộng đồng không chính thức, độc lập với nhà phát triển game. Mọi chỉnh sửa tệp game đều tự sao lưu vào `_Backups\` và có thể hoàn tác trong mục **Khôi phục**.
