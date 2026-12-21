// Silvernia Hub — Unified In-Game Control Center ReShade 6.8 Add-on (API 20, ImGui 1.92.5)
// Consolidates DLSS 5 NR, MFG 6x, Low Latency, Single FPS HUD, Color Filter Presets,
// FreeCam/Anti-Dither live controls, and sp_pak_mount.asi Live Mount into one Home menu.

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif

#define ImTextureID ImU64
#include <imgui.h>
#include <windows.h>
#include <reshade.hpp>

#include <algorithm>
#include <atomic>
#include <cctype>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <mutex>
#include <sstream>
#include <string>
#include <vector>

namespace fs = std::filesystem;

extern "C" __declspec(dllexport) const char *NAME = "Silvernia Hub";
extern "C" __declspec(dllexport) const char *DESCRIPTION =
    "Unified Silver Palace in-game control center (Graphics, FPS, Color Filters, FreeCam & Live Mod Mount)";

namespace {

struct PresetEntry {
    std::string name;
    std::string full_path;
};

struct FreeCamState {
    bool installed = false;
    bool anti_dither = true;
    int speed = 600;
    float sensitivity = 0.10f;
    int fast = 4;
    bool active_now = false;
    bool dither_now = true;
    bool locked_now = false;
    std::string raw_status;
};

std::mutex g_mutex;
std::string g_base_dir;
std::vector<PresetEntry> g_presets;
FreeCamState g_freecam;
std::string g_pak_summary = "Waiting for sp_pak_mount.log...";
std::string g_banner_msg;
ULONGLONG g_banner_until_ms = 0;
std::atomic<int> g_focus_hub_frames{0};
bool g_prev_lbracket = false;
bool g_prev_rbracket = false;
ULONGLONG g_last_refresh_ms = 0;

static std::string to_lower_ascii(std::string s) {
    for (char &c : s) {
        c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }
    return s;
}

static std::string trim_copy(const std::string &s) {
    size_t a = 0;
    while (a < s.size() && (s[a] == ' ' || s[a] == '\t' || s[a] == '\r' || s[a] == '\n')) ++a;
    size_t b = s.size();
    while (b > a && (s[b - 1] == ' ' || s[b - 1] == '\t' || s[b - 1] == '\r' || s[b - 1] == '\n')) --b;
    return s.substr(a, b - a);
}

static void set_banner(const std::string &msg, DWORD duration_ms = 3500) {
    g_banner_msg = msg;
    g_banner_until_ms = GetTickCount64() + duration_ms;
}

static std::string get_base_dir() {
    if (!g_base_dir.empty()) return g_base_dir;
    char buf[MAX_PATH * 2] = {};
    size_t sz = sizeof(buf);
    reshade::get_reshade_base_path(buf, &sz);
    if (buf[0] != '\0') {
        g_base_dir = buf;
        while (!g_base_dir.empty() && (g_base_dir.back() == '\\' || g_base_dir.back() == '/')) {
            g_base_dir.pop_back();
        }
        return g_base_dir;
    }
    char mod_path[MAX_PATH * 2] = {};
    if (GetModuleFileNameA(nullptr, mod_path, static_cast<DWORD>(sizeof(mod_path))) > 0) {
        try {
            g_base_dir = fs::path(mod_path).parent_path().string();
        } catch (...) {}
    }
    return g_base_dir;
}

static int cfg_get_int(reshade::api::effect_runtime *rt, const char *sec, const char *key, int fallback) {
    char buf[64] = {};
    size_t sz = sizeof(buf);
    if (!reshade::get_config_value(rt, sec, key, buf, &sz) || buf[0] == '\0') return fallback;
    char *endp = nullptr;
    long v = std::strtol(buf, &endp, 10);
    return (endp && endp != buf) ? static_cast<int>(v) : fallback;
}

static float cfg_get_float(reshade::api::effect_runtime *rt, const char *sec, const char *key, float fallback) {
    char buf[64] = {};
    size_t sz = sizeof(buf);
    if (!reshade::get_config_value(rt, sec, key, buf, &sz) || buf[0] == '\0') return fallback;
    char *endp = nullptr;
    float v = std::strtof(buf, &endp);
    return (endp && endp != buf) ? v : fallback;
}

static void cfg_set_int(reshade::api::effect_runtime *rt, const char *sec, const char *key, int val) {
    char buf[32];
    std::snprintf(buf, sizeof(buf), "%d", val);
    reshade::set_config_value(rt, sec, key, static_cast<const char *>(buf));
}

static void cfg_set_str(reshade::api::effect_runtime *rt, const char *sec, const char *key, const char *val) {
    reshade::set_config_value(rt, sec, key, val);
}

static bool is_excluded_ini(const std::string &lower_name) {
    return lower_name == "reshade.ini" || lower_name == "reshade2.ini" ||
           lower_name == "mfgadaunlock.ini" || lower_name == "ue4ss-settings.ini" ||
           lower_name == "freecam.ini" || lower_name == "engine.ini";
}

static void scan_presets_unlocked(reshade::api::effect_runtime *rt) {
    g_presets.clear();
    const std::string base = get_base_dir();
    if (base.empty()) return;

    std::vector<fs::path> roots;
    try {
        roots.push_back(fs::path(base) / "reshade-shaders" / "Presets");
        roots.push_back(fs::path(base) / "DLSS5-XeFG-ReShade" / "Presets");
        roots.push_back(fs::path(base) / "Presets");
        if (rt) {
            char cur_buf[MAX_PATH * 2] = {};
            size_t sz = sizeof(cur_buf);
            rt->get_current_preset_path(cur_buf, &sz);
            if (cur_buf[0] != '\0') {
                fs::path cp(cur_buf);
                if (cp.is_relative()) cp = fs::path(base) / cp;
                fs::path parent = cp.parent_path();
                if (!parent.empty()) roots.push_back(parent);
            }
        }
    } catch (...) {}

    std::vector<std::string> seen;
    for (const auto &root : roots) {
        try {
            if (!fs::exists(root) || !fs::is_directory(root)) continue;
            for (const auto &entry : fs::recursive_directory_iterator(
                     root, fs::directory_options::skip_permission_denied)) {
                if (!entry.is_regular_file()) continue;
                const fs::path p = entry.path();
                if (to_lower_ascii(p.extension().string()) != ".ini") continue;
                const std::string fname = p.filename().string();
                if (is_excluded_ini(to_lower_ascii(fname))) continue;
                std::error_code ec;
                fs::path norm = fs::weakly_canonical(p, ec);
                std::string full = (ec ? p : norm).string();
                std::string key = to_lower_ascii(full);
                if (std::find(seen.begin(), seen.end(), key) != seen.end()) continue;
                seen.push_back(key);
                g_presets.push_back({p.stem().string(), full});
            }
        } catch (...) {}
    }

    std::sort(g_presets.begin(), g_presets.end(), [](const PresetEntry &a, const PresetEntry &b) {
        bool a_dis = to_lower_ascii(a.name) == "disabled";
        bool b_dis = to_lower_ascii(b.name) == "disabled";
        if (a_dis != b_dis) return a_dis;
        return to_lower_ascii(a.name) < to_lower_ascii(b.name);
    });
}

static void cycle_preset(reshade::api::effect_runtime *rt, int delta) {
    if (!rt) return;
    std::lock_guard<std::mutex> lk(g_mutex);
    if (g_presets.empty()) scan_presets_unlocked(rt);
    if (g_presets.empty()) return;

    char cur_buf[MAX_PATH * 2] = {};
    size_t sz = sizeof(cur_buf);
    rt->get_current_preset_path(cur_buf, &sz);
    std::string cur_key;
    try {
        fs::path cp(cur_buf);
        if (cp.is_relative() && !get_base_dir().empty()) cp = fs::path(get_base_dir()) / cp;
        std::error_code ec;
        cur_key = to_lower_ascii(fs::weakly_canonical(cp, ec).string());
    } catch (...) {
        cur_key = to_lower_ascii(cur_buf);
    }

    int idx = -1;
    for (int i = 0; i < static_cast<int>(g_presets.size()); ++i) {
        if (to_lower_ascii(g_presets[i].full_path) == cur_key) {
            idx = i;
            break;
        }
    }
    int n = static_cast<int>(g_presets.size());
    int next = (idx < 0) ? 0 : ((idx + delta) % n + n) % n;
    rt->set_current_preset_path(g_presets[next].full_path.c_str());
    set_banner("Filter: " + g_presets[next].name, 2500);
}

static fs::path freecam_dir() {
    return fs::path(get_base_dir()) / "ue4ss" / "Mods" / "FreeCamDither";
}

static void read_freecam_unlocked() {
    FreeCamState st;
    try {
        fs::path dir = freecam_dir();
        fs::path ini = dir / "freecam.ini";
        if (fs::is_regular_file(ini)) {
            st.installed = true;
            std::ifstream in(ini);
            std::string line;
            while (std::getline(in, line)) {
                std::string t = trim_copy(line);
                if (t.empty() || t[0] == '#' || t[0] == ';') continue;
                size_t eq = t.find('=');
                if (eq == std::string::npos) continue;
                std::string k = to_lower_ascii(trim_copy(t.substr(0, eq)));
                std::string v = trim_copy(t.substr(eq + 1));
                if (k == "anti_dither") st.anti_dither = (v != "0");
                else if (k == "speed") st.speed = std::clamp(std::atoi(v.c_str()), 50, 4000);
                else if (k == "sensitivity") st.sensitivity = std::clamp(static_cast<float>(std::atof(v.c_str())), 0.01f, 1.0f);
                else if (k == "fast") st.fast = std::clamp(std::atoi(v.c_str()), 1, 20);
            }
        }
        fs::path status_f = dir / "status.txt";
        if (fs::is_regular_file(status_f)) {
            std::ifstream sin(status_f);
            std::string line;
            if (std::getline(sin, line)) {
                st.raw_status = trim_copy(line);
                st.active_now = (st.raw_status.find("en=1") != std::string::npos);
                st.dither_now = (st.raw_status.find("dither=1") != std::string::npos);
                st.locked_now = (st.raw_status.find("lock=1") != std::string::npos);
            }
        }
    } catch (...) {}
    g_freecam = st;
}

static bool write_freecam_ini_unlocked() {
    try {
        fs::path ini = freecam_dir() / "freecam.ini";
        if (!fs::is_regular_file(ini)) return false;

        std::vector<std::string> lines;
        {
            std::ifstream in(ini);
            std::string line;
            while (std::getline(in, line)) {
                if (!line.empty() && line.back() == '\r') line.pop_back();
                lines.push_back(line);
            }
        }

        char sens_buf[32];
        std::snprintf(sens_buf, sizeof(sens_buf), "%.2f", g_freecam.sensitivity);
        const std::pair<const char *, std::string> updates[] = {
            {"anti_dither", g_freecam.anti_dither ? "1" : "0"},
            {"speed", std::to_string(g_freecam.speed)},
            {"sensitivity", sens_buf},
            {"fast", std::to_string(g_freecam.fast)},
        };

        for (const auto &kv : updates) {
            bool found = false;
            for (auto &line : lines) {
                std::string t = trim_copy(line);
                if (t.empty() || t[0] == '#' || t[0] == ';') continue;
                size_t eq = t.find('=');
                if (eq == std::string::npos) continue;
                if (to_lower_ascii(trim_copy(t.substr(0, eq))) == kv.first) {
                    line = std::string(kv.first) + "=" + kv.second;
                    found = true;
                    break;
                }
            }
            if (!found) lines.push_back(std::string(kv.first) + "=" + kv.second);
        }

        std::ofstream out(ini, std::ios::binary | std::ios::trunc);
        for (const auto &l : lines) {
            out << l << "\r\n";
        }
        return out.good();
    } catch (...) {
        return false;
    }
}

static void read_pak_log_unlocked() {
    try {
        fs::path log_p = fs::path(get_base_dir()) / "Everlight" / "sp_pak_mount.log";
        if (!fs::is_regular_file(log_p)) {
            g_pak_summary = "sp_pak_mount.log not found (Everlight mod loader inactive).";
            return;
        }
        std::ifstream in(log_p);
        std::string line, last_summary;
        while (std::getline(in, line)) {
            std::string t = trim_copy(line);
            if (t.find("pass(") != std::string::npos || t.find("Mount(") != std::string::npos ||
                t.find("ready (") != std::string::npos) {
                last_summary = t;
            }
        }
        g_pak_summary = last_summary.empty() ? "sp_pak_mount.asi loaded." : last_summary;
    } catch (...) {
        g_pak_summary = "Unable to read sp_pak_mount.log.";
    }
}

static void trigger_live_pak_mount() {
    try {
        fs::path ev_dir = fs::path(get_base_dir()) / "Everlight";
        if (!fs::is_directory(ev_dir)) {
            set_banner("Everlight folder not found.", 3000);
            return;
        }
        fs::path trig = ev_dir / "sp_pak_mount.trigger";
        std::ofstream out(trig, std::ios::binary | std::ios::trunc);
        out << "hub\n";
        out.close();
        set_banner("Triggered live PAK mount! Check log in 1s.", 3500);
    } catch (...) {
        set_banner("Failed to write live-mount trigger.", 3000);
    }
}

static bool on_open_overlay(reshade::api::effect_runtime *rt, bool open, reshade::api::input_source) {
    if (!open) return false;
    g_focus_hub_frames.store(2);
    std::lock_guard<std::mutex> lk(g_mutex);
    scan_presets_unlocked(rt);
    read_freecam_unlocked();
    read_pak_log_unlocked();
    g_last_refresh_ms = GetTickCount64();
    return false;
}

static void on_reshade_present(reshade::api::effect_runtime *rt) {
    // Lightweight Ctrl+[ / Ctrl+] quick preset cycle (replaces sp-filters.addon64 / Azur filter switcher)
    if (!rt) return;
    bool ctrl = rt->is_key_down(VK_CONTROL);
    bool lb = ctrl && rt->is_key_down(VK_OEM_4); // '['
    bool rb = ctrl && rt->is_key_down(VK_OEM_6); // ']'
    if (lb && !g_prev_lbracket) cycle_preset(rt, -1);
    if (rb && !g_prev_rbracket) cycle_preset(rt, +1);
    g_prev_lbracket = lb;
    g_prev_rbracket = rb;
}

static void draw_silvernia_hub(reshade::api::effect_runtime *rt) {
    if (!rt) return;

    int focus_rem = g_focus_hub_frames.load();
    if (focus_rem > 0) {
        ImGui::SetWindowFocus("Silvernia Hub");
        g_focus_hub_frames.store(focus_rem - 1);
    }

    // Refresh lightweight status files once per second while open
    ULONGLONG now = GetTickCount64();
    if (now - g_last_refresh_ms > 1000) {
        std::lock_guard<std::mutex> lk(g_mutex);
        read_freecam_unlocked();
        read_pak_log_unlocked();
        g_last_refresh_ms = now;
    }

    const ImVec4 gold(0.85f, 0.70f, 0.42f, 1.0f);
    const ImVec4 green(0.45f, 0.85f, 0.58f, 1.0f);
    const ImVec4 muted(0.68f, 0.65f, 0.60f, 1.0f);

    ImGui::TextColored(gold, "SILVERNIA HUB  |  Silver Palace Control Center");
    ImGui::TextColored(muted, "All-in-one in-game overlay (Home). No duplicate floating panels.");

    if (!g_banner_msg.empty() && now < g_banner_until_ms) {
        ImGui::Spacing();
        ImGui::TextColored(green, ">> %s", g_banner_msg.c_str());
    }
    ImGui::Spacing();

    if (ImGui::BeginTabBar("SilverniaMainTabs")) {
        // ====================================================================
        // TAB 1: Graphics, MFG 6x, DLSS 5 NR & Single FPS Counter
        // ====================================================================
        if (ImGui::BeginTabItem("Graphics & FPS")) {
            ImGui::SeparatorText("Single FPS Counter (HUD)");
            {
                int show_fps = std::clamp(cfg_get_int(rt, "OVERLAY", "ShowFPS", 1), 0, 2);
                const char *fps_modes[] = {"Off", "Compact (FPS only)", "Detailed (FPS + GPU/CPU)"};
                ImGui::SetNextItemWidth(220.0f);
                if (ImGui::Combo("FPS Display", &show_fps, fps_modes, 3)) {
                    cfg_set_int(rt, "OVERLAY", "ShowFPS", show_fps);
                }
                int fps_pos = std::clamp(cfg_get_int(rt, "OVERLAY", "FPSPosition", 1), 0, 3);
                const char *corners[] = {"Top-Left", "Top-Right", "Bottom-Left", "Bottom-Right"};
                ImGui::SetNextItemWidth(220.0f);
                if (ImGui::Combo("FPS Corner", &fps_pos, corners, 4)) {
                    cfg_set_int(rt, "OVERLAY", "FPSPosition", fps_pos);
                }
                bool show_ft = cfg_get_int(rt, "OVERLAY", "ShowFrameTime", 0) != 0;
                if (ImGui::Checkbox("Show Frametime (ms)", &show_ft)) {
                    cfg_set_int(rt, "OVERLAY", "ShowFrameTime", show_ft ? 1 : 0);
                }
                ImGui::SameLine();
                bool show_clk = cfg_get_int(rt, "OVERLAY", "ShowClock", 0) != 0;
                if (ImGui::Checkbox("Show Clock", &show_clk)) {
                    cfg_set_int(rt, "OVERLAY", "ShowClock", show_clk ? 1 : 0);
                }
            }

            ImGui::Spacing();
            ImGui::SeparatorText("MFG 6x & Low Latency (RenoDX.MFGUnlock)");
            {
                bool mfg_on = cfg_get_int(rt, "RenoDX.MFGUnlock", "Enabled", 1) != 0;
                if (ImGui::Checkbox("Enable MFG Unlock", &mfg_on)) {
                    cfg_set_int(rt, "RenoDX.MFGUnlock", "Enabled", mfg_on ? 1 : 0);
                    set_banner(mfg_on ? "MFG Unlock enabled." : "MFG Unlock disabled.");
                }
                ImGui::SameLine();
                if (ImGui::SmallButton("Open MFG Native Tab")) {
                    ImGui::SetWindowFocus("MFG Unlock");
                }

                int mult = std::clamp(cfg_get_int(rt, "RenoDX.MFGUnlock", "ForceMultiplier", 6), 2, 6);
                ImGui::AlignTextToFramePadding();
                ImGui::TextUnformatted("Multiplier:");
                for (int m = 2; m <= 6; ++m) {
                    ImGui::SameLine();
                    char lbl[16];
                    std::snprintf(lbl, sizeof(lbl), "%dx##mfgm%d", m, m);
                    bool active = (mult == m);
                    if (active) ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.68f, 0.52f, 0.24f, 0.90f));
                    if (ImGui::Button(lbl, ImVec2(42.0f, 0.0f))) {
                        cfg_set_int(rt, "RenoDX.MFGUnlock", "ForceMultiplier", m);
                        cfg_set_int(rt, "RenoDX.MFGUnlock", "MaxCount", m);
                        cfg_set_int(rt, "RenoDX.MFGUnlock", "DynamicMaxMultiplier", m);
                        set_banner("MFG Multiplier set to " + std::to_string(m) + "x (saved to ReShade.ini)");
                    }
                    if (active) ImGui::PopStyleColor(1);
                }

                bool dmfg = cfg_get_int(rt, "RenoDX.MFGUnlock", "DynamicMFG", 1) != 0;
                if (ImGui::Checkbox("Dynamic MFG", &dmfg)) {
                    cfg_set_int(rt, "RenoDX.MFGUnlock", "DynamicMFG", dmfg ? 1 : 0);
                }
                ImGui::SameLine();
                bool vrr = cfg_get_int(rt, "RenoDX.MFGUnlock", "ReflexVrrHeadroomEnabled", 1) != 0;
                if (ImGui::Checkbox("VRR Headroom", &vrr)) {
                    cfg_set_int(rt, "RenoDX.MFGUnlock", "ReflexVrrHeadroomEnabled", vrr ? 1 : 0);
                }

                int target_fps = std::clamp(cfg_get_int(rt, "RenoDX.MFGUnlock", "DynamicTargetFPS", 0), 0, 240);
                ImGui::SetNextItemWidth(220.0f);
                if (ImGui::SliderInt("Dynamic Target FPS (0=Auto)", &target_fps, 0, 240)) {
                    cfg_set_int(rt, "RenoDX.MFGUnlock", "DynamicTargetFPS", target_fps);
                }

                int reflex_raw = cfg_get_int(rt, "RenoDX.MFGUnlock", "ReflexModeOverride", 3);
                int reflex_idx = (reflex_raw == 3) ? 2 : (reflex_raw == 1 ? 1 : 0);
                const char *reflex_opts[] = {"Off (0)", "Reflex On (1)", "Reflex On + Boost (3)"};
                ImGui::SetNextItemWidth(220.0f);
                if (ImGui::Combo("NVIDIA Reflex", &reflex_idx, reflex_opts, 3)) {
                    int val = (reflex_idx == 2) ? 3 : (reflex_idx == 1 ? 1 : 0);
                    cfg_set_int(rt, "RenoDX.MFGUnlock", "ReflexModeOverride", val);
                }
            }

            ImGui::Spacing();
            ImGui::SeparatorText("DLSS 5 Neural Rendering (RenoDX.DLSS5)");
            {
                bool nr_on = cfg_get_int(rt, "RenoDX.DLSS5", "NeuralUplift", 1) != 0;
                if (ImGui::Checkbox("Enable DLSS 5 NR (Hotkey: F6)", &nr_on)) {
                    cfg_set_int(rt, "RenoDX.DLSS5", "NeuralUplift", nr_on ? 1 : 0);
                }
                ImGui::SameLine();
                if (ImGui::SmallButton("Open DLSS5 Native Tab")) {
                    ImGui::SetWindowFocus("###addons");
                }

                int passes = std::clamp(cfg_get_int(rt, "RenoDX.DLSS5", "NRPasses", 1), 1, 3);
                ImGui::AlignTextToFramePadding();
                ImGui::TextUnformatted("NR Passes:");
                for (int p = 1; p <= 3; ++p) {
                    ImGui::SameLine();
                    char lbl[16];
                    std::snprintf(lbl, sizeof(lbl), "%d Pass##nrp%d", p, p);
                    bool active = (passes == p);
                    if (active) ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.68f, 0.52f, 0.24f, 0.90f));
                    if (ImGui::Button(lbl, ImVec2(64.0f, 0.0f))) {
                        cfg_set_int(rt, "RenoDX.DLSS5", "NRPasses", p);
                        set_banner("DLSS5 NR Passes set to " + std::to_string(p));
                    }
                    if (active) ImGui::PopStyleColor(1);
                }

                float scale = cfg_get_float(rt, "RenoDX.DLSS5", "NRResolutionScale", 0.50f);
                const float scales[] = {0.50f, 0.55f, 0.67f, 0.75f, 1.00f};
                const char *scale_lbls[] = {"50%", "55%", "67%", "75%", "100%"};
                ImGui::AlignTextToFramePadding();
                ImGui::TextUnformatted("NR Scale: ");
                for (int i = 0; i < 5; ++i) {
                    ImGui::SameLine();
                    bool active = (std::abs(scale - scales[i]) < 0.03f);
                    if (active) ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.68f, 0.52f, 0.24f, 0.90f));
                    if (ImGui::Button(scale_lbls[i], ImVec2(48.0f, 0.0f))) {
                        char sb[16];
                        std::snprintf(sb, sizeof(sb), "%.2f", scales[i]);
                        cfg_set_str(rt, "RenoDX.DLSS5", "NRResolutionScale", sb);
                        cfg_set_int(rt, "RenoDX.DLSS5", "NRFollowInputRes", scales[i] >= 0.99f ? 1 : 0);
                        set_banner(std::string("DLSS5 NR Scale set to ") + scale_lbls[i]);
                    }
                    if (active) ImGui::PopStyleColor(1);
                }

                int vram_buf = std::clamp(cfg_get_int(rt, "RenoDX.DLSS5", "NRVramBuffering", 2), 0, 2);
                const char *vram_opts[] = {"Default (0)", "Balanced (1)", "Minimal - 8GB GPU (2)"};
                ImGui::SetNextItemWidth(220.0f);
                if (ImGui::Combo("VRAM Buffering", &vram_buf, vram_opts, 3)) {
                    cfg_set_int(rt, "RenoDX.DLSS5", "NRVramBuffering", vram_buf);
                }
                bool half_of = cfg_get_int(rt, "RenoDX.DLSS5", "NROpticalFlowHalf", 1) != 0;
                if (ImGui::Checkbox("Half-Res Optical Flow (Lower Latency)", &half_of)) {
                    cfg_set_int(rt, "RenoDX.DLSS5", "NROpticalFlowHalf", half_of ? 1 : 0);
                }
            }
            ImGui::EndTabItem();
        }

        // ====================================================================
        // TAB 2: Color Filters (ReShade Presets)
        // ====================================================================
        if (ImGui::BeginTabItem("Color Filters")) {
            bool fx_on = rt->get_effects_state();
            if (ImGui::Checkbox("Enable Color Filter Effects", &fx_on)) {
                rt->set_effects_state(fx_on);
                set_banner(fx_on ? "ReShade effects enabled." : "ReShade effects paused.");
            }

            char cur_buf[MAX_PATH * 2] = {};
            size_t sz = sizeof(cur_buf);
            rt->get_current_preset_path(cur_buf, &sz);
            std::string cur_name = "(none)";
            std::string cur_key;
            try {
                fs::path cp(cur_buf);
                if (cp.is_relative() && !get_base_dir().empty()) cp = fs::path(get_base_dir()) / cp;
                cur_name = cp.stem().string();
                std::error_code ec;
                cur_key = to_lower_ascii(fs::weakly_canonical(cp, ec).string());
            } catch (...) {}

            ImGui::Text("Active Preset:");
            ImGui::SameLine();
            ImGui::TextColored(gold, "%s", cur_name.c_str());

            if (ImGui::Button("< Prev (Ctrl+[)")) cycle_preset(rt, -1);
            ImGui::SameLine();
            if (ImGui::Button("Next (Ctrl+]) >")) cycle_preset(rt, +1);
            ImGui::SameLine();
            if (ImGui::Button("Rescan")) {
                std::lock_guard<std::mutex> lk(g_mutex);
                scan_presets_unlocked(rt);
                set_banner("Found " + std::to_string(g_presets.size()) + " presets.");
            }
            ImGui::SameLine();
            if (ImGui::Button("Save")) {
                rt->save_current_preset();
                set_banner("Saved current preset.");
            }
            ImGui::SameLine();
            if (ImGui::Button("Reload")) {
                rt->reload_effect_next_frame(nullptr);
                set_banner("Reloading shaders...");
            }

            ImGui::Spacing();
            if (ImGui::BeginChild("PresetScroll", ImVec2(0.0f, 300.0f), ImGuiChildFlags_Borders)) {
                std::lock_guard<std::mutex> lk(g_mutex);
                if (g_presets.empty()) {
                    ImGui::TextColored(muted, "No .ini filter presets found. Click Rescan or install a Filter Pack in Silvernia Launcher.");
                } else {
                    for (int i = 0; i < static_cast<int>(g_presets.size()); ++i) {
                        const auto &pr = g_presets[i];
                        bool selected = (to_lower_ascii(pr.full_path) == cur_key);
                        ImGui::PushID(i);
                        if (selected) ImGui::PushStyleColor(ImGuiCol_Text, gold);
                        if (ImGui::Selectable(pr.name.c_str(), selected)) {
                            rt->set_current_preset_path(pr.full_path.c_str());
                            set_banner("Applied filter: " + pr.name);
                        }
                        if (selected) ImGui::PopStyleColor(1);
                        ImGui::PopID();
                    }
                }
            }
            ImGui::EndChild();
            ImGui::EndTabItem();
        }

        // ====================================================================
        // TAB 3: Camera (FreeCam / Anti-Dither) & Live PAK Mod Mounter
        // ====================================================================
        if (ImGui::BeginTabItem("Camera & Mods")) {
            std::lock_guard<std::mutex> lk(g_mutex);
            ImGui::SeparatorText("FreeCam & Anti-Dither (Live Reload 0.2s)");
            if (!g_freecam.installed) {
                ImGui::TextColored(muted, "FreeCamDither is not enabled. Enable it from Silvernia Launcher -> Mods.");
            } else {
                ImGui::Text("Live Status:  FreeCam=%s  |  Anti-Dither=%s  |  Lock=%s",
                            g_freecam.active_now ? "ON" : "OFF",
                            g_freecam.dither_now ? "ON" : "OFF",
                            g_freecam.locked_now ? "ON" : "OFF");

                bool changed = false;
                if (ImGui::Checkbox("Anti-Dither (Prevent character fade near camera)", &g_freecam.anti_dither)) {
                    changed = true;
                }
                ImGui::SetNextItemWidth(240.0f);
                if (ImGui::SliderInt("Camera Speed", &g_freecam.speed, 100, 2500)) {
                    changed = true;
                }
                ImGui::SetNextItemWidth(240.0f);
                if (ImGui::SliderFloat("Mouse Sensitivity", &g_freecam.sensitivity, 0.02f, 0.50f, "%.2f")) {
                    changed = true;
                }
                ImGui::SetNextItemWidth(240.0f);
                if (ImGui::SliderInt("Shift Speed Multiplier", &g_freecam.fast, 1, 10)) {
                    changed = true;
                }
                if (ImGui::SmallButton("Reset Camera Defaults")) {
                    g_freecam.anti_dither = true;
                    g_freecam.speed = 600;
                    g_freecam.sensitivity = 0.10f;
                    g_freecam.fast = 4;
                    changed = true;
                }
                if (changed) {
                    if (write_freecam_ini_unlocked()) {
                        set_banner("Updated freecam.ini (applies live in 0.2s).");
                    } else {
                        set_banner("Failed to write freecam.ini.");
                    }
                }
                ImGui::TextColored(muted, "Keys: F9 = FreeCam | F10 = Anti-Dither | F11 = Lock | WASD/Space/LCtrl = Move");
            }

            ImGui::Spacing();
            ImGui::SeparatorText("Live PAK Mod Mounter (sp_pak_mount.asi)");
            ImGui::TextWrapped("%s", g_pak_summary.c_str());
            ImGui::Spacing();
            ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.68f, 0.52f, 0.24f, 0.90f));
            if (ImGui::Button("Live-Mount New PAK Mods Now")) {
                trigger_live_pak_mount();
            }
            ImGui::PopStyleColor(1);
            ImGui::SameLine();
            if (ImGui::Button("Refresh Status")) {
                read_pak_log_unlocked();
            }
            ImGui::TextColored(muted, "Shortcut: Ctrl + Shift + F10 mounts newly added SilverPalaceMods without restart.");
            ImGui::EndTabItem();
        }

        // ====================================================================
        // TAB 4: Unified Hotkeys & Built-in Tabs
        // ====================================================================
        if (ImGui::BeginTabItem("Hotkeys & Panels")) {
            ImGui::SeparatorText("Unified Silvernia Hotkeys");
            ImGui::BulletText("Home                : Open / Close Silvernia Hub (all controls)");
            ImGui::BulletText("F6                  : Quick Toggle DLSS 5 Neural Rendering");
            ImGui::BulletText("Ctrl + [ / Ctrl + ] : Previous / Next Color Filter Preset");
            ImGui::BulletText("F9                  : Toggle FreeCam");
            ImGui::BulletText("F10                 : Toggle Anti-Dither (No fade near camera)");
            ImGui::BulletText("F11                 : Lock / Unlock FreeCam position");
            ImGui::BulletText("Ctrl + Shift + F10  : Live-Mount newly added PAK mods");

            ImGui::Spacing();
            ImGui::SeparatorText("Quick Jump Inside This Window");
            if (ImGui::Button("ReShade Shaders")) ImGui::SetWindowFocus("###home");
            ImGui::SameLine();
            if (ImGui::Button("DLSS5 NR (Add-ons)")) ImGui::SetWindowFocus("###addons");
            ImGui::SameLine();
            if (ImGui::Button("MFG Unlock")) ImGui::SetWindowFocus("MFG Unlock");
            ImGui::SameLine();
            if (ImGui::Button("Settings")) ImGui::SetWindowFocus("###settings");

            ImGui::Spacing();
            if (ImGui::Button("Close Overlay (Home)")) {
                rt->open_overlay(false, reshade::api::input_source::keyboard);
            }
            ImGui::EndTabItem();
        }

        ImGui::EndTabBar();
    }
}

} // namespace

BOOL WINAPI DllMain(HINSTANCE hinst, DWORD reason, LPVOID) {
    switch (reason) {
    case DLL_PROCESS_ATTACH:
        DisableThreadLibraryCalls(hinst);
        if (!reshade::register_addon(hinst)) return FALSE;
        reshade::register_overlay("Silvernia Hub", &draw_silvernia_hub);
        reshade::register_event<reshade::addon_event::reshade_open_overlay>(&on_open_overlay);
        reshade::register_event<reshade::addon_event::reshade_present>(&on_reshade_present);
        reshade::log::message(reshade::log::level::info, "[Silvernia Hub] Unified in-game control center loaded (ReShade API 20 / ImGui 1.92.5).");
        break;
    case DLL_PROCESS_DETACH:
        reshade::unregister_event<reshade::addon_event::reshade_present>(&on_reshade_present);
        reshade::unregister_event<reshade::addon_event::reshade_open_overlay>(&on_open_overlay);
        reshade::unregister_overlay("Silvernia Hub", &draw_silvernia_hub);
        reshade::unregister_addon(hinst);
        break;
    }
    return TRUE;
}
