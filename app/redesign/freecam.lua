-- SPFreeCamCustom - private UE4SS Lua mod for Silver Palace (custom v2)
-- Companion native core: spfc.dll (same folder as this mod)
--
-- The Lua side:
--   * finds SPPlayerCameraManager / SPPlayerController / SPCameraGameSystem
--   * writes the camera manager address to pcm_addr.txt ONLY when it changes
--   * when freecam is enabled (state.txt == 1), freezes player look/move input through
--     PlayerController UFUNCTIONs instead of installing a global keyboard hook
--   * calls SetIgnoreDither on SPCameraGameSystem (anti-dither, always on)
--   * logs clear self-check warnings if classes/functions are missing after a game update
--
-- No key hooks, no memory writes, no external command files.

local function log(m)
    print("[SPFreeCamCustom] " .. tostring(m) .. "\n")
end

log("loaded custom v2")

local function script_dir()
    local ok, info = pcall(function() return debug.getinfo(1, "S") end)
    local src = (ok and info and info.source) or ""
    src = src:gsub("^@", ""):gsub("/", "\\")
    local d = src:match("^(.*)\\[^\\]+$") or "."
    return d
end

local SCRDIR = script_dir()
local MODDIR = SCRDIR:match("^(.*)\\[^\\]+$") or SCRDIR
-- UE4SS reports this path in UTF-8, but loadlib and io.open expect the system
-- code page. Outside ASCII, name the files relative to the game's program.
-- Windows looks for a DLL there first, and the game also works from there.
local NEAR = "ue4ss\\Mods\\FreeCamDither"
local ADDR = "pcm_addr.txt"
local STATE = "state.txt"
log("moddir=" .. MODDIR)

local function load_core()
    local f, _, stage = package.loadlib(MODDIR .. "\\spfc.dll", "sp_exec")
    if not f and stage == "open" then f, _, stage = package.loadlib(NEAR .. "\\spfc.dll", "sp_exec") end
    if f then
        pcall(f)
        log("core load=true")
    else
        -- Our own word only. UE4SS cannot print a localized system message.
        log("WARN core load=false err=" .. (stage == "init" and "init" or "open"))
    end
end
load_core()

-- The last way is for a game that works from another folder. It changes how
-- file names are read for the duration of one open call.
local WAYS = {
    {"direct", function(name, mode) return io.open(MODDIR .. "\\" .. name, mode) end},
    {"relative", function(name, mode) return io.open(NEAR .. "\\" .. name, mode) end},
    {"utf8", function(name, mode)
        local before = os.setlocale(nil, "ctype")
        if not before or not os.setlocale(".UTF-8", "ctype") then return nil end
        local f = io.open(MODDIR .. "\\" .. name, mode)
        os.setlocale(before, "ctype")
        return f
    end}
}
local way, lost = nil, false
local function reaches(open)
    local f = open("Scripts\\main.lua", "r")
    if f then f:close() end
    return f ~= nil
end
-- The core writes its state files later. Only look for another way when even
-- this script cannot be opened anymore.
local function open_file(name, mode)
    local f = way and way[2](name, mode)
    if f or (way and reaches(way[2])) then return f end
    for _, other in ipairs(WAYS) do
        if reaches(other[2]) then
            way, lost = other, false
            log("files " .. other[1])
            return other[2](name, mode)
        end
    end
    if not lost then log("WARN files unavailable") end
    lost = true
end

local last_pa = nil
local last_enabled = nil
local last_blocked_pc = nil
local warned = {}
local function warn_once(key, msg)
    if not warned[key] then
        warned[key] = true
        log("WARN " .. msg)
    end
end

local function read_state()
    local fh = open_file(STATE, "r")
    if not fh then return nil end
    local s = fh:read("*l")
    fh:close()
    if not s then return nil end
    return s:match("%d+")
end

local DITHER = "dither_state.txt"
local anti_dither_on = nil
local dither_off_applied = false

local function read_dither_state()
    local fh = open_file(DITHER, "r")
    if not fh then return nil end
    local s = fh:read("*l")
    fh:close()
    if not s then return nil end
    return (s:match("%d+") == "1")
end

-- Object caches: IsValid() every tick is cheap; FindFirstOf only on first use / after object invalidation.
local cached_pcm, cached_pc, cached_cgs = nil, nil, nil
local function get_pcm()
    if cached_pcm and cached_pcm:IsValid() then return cached_pcm end
    cached_pcm = FindFirstOf("SPPlayerCameraManager")
    return cached_pcm
end
local function get_pc()
    if cached_pc and cached_pc:IsValid() then return cached_pc end
    cached_pc = FindFirstOf("SPPlayerController")
    return cached_pc
end
local function get_cgs()
    if cached_cgs and cached_cgs:IsValid() then return cached_cgs end
    cached_cgs = FindFirstOf("SPCameraGameSystem")
    return cached_cgs
end

local function apply_input_block(pc, want)
    if not (pc and pc:IsValid()) then return false end
    local okA, okB
    if want then
        okA = pcall(function() pc:SetIgnoreMoveInput(true) end)
        okB = pcall(function() pc:SetIgnoreLookInput(true) end)
    else
        okA = pcall(function() pc:ResetIgnoreMoveInput() end)
        okB = pcall(function() pc:ResetIgnoreLookInput() end)
        if not okA then okA = pcall(function() pc:SetIgnoreMoveInput(false) end) end
        if not okB then okB = pcall(function() pc:SetIgnoreLookInput(false) end) end
    end
    if not (okA and okB) then
        warn_once("blockinput", "player input block/unblock API failed (keyboard_hook=1 fallback available)")
    end
    return okA and okB
end

local tick_n = 0

local function tick()
    tick_n = tick_n + 1

    -- 1) camera manager address for spfc.dll (write only when changed)
    local pcm = get_pcm()
    local pcm_valid = (pcm and pcm:IsValid())
    if pcm_valid then
        local pa = nil
        pcall(function() pa = pcm:GetAddress() end)
        if pa and pa ~= last_pa then
            local fh = open_file(ADDR, "w")
            if fh then
                fh:write(string.format("%x\n", pa))
                fh:close()
                last_pa = pa
            end
        end
        if tick_n % 10 == 0 then
            local p, y = "?", "?"
            pcall(function()
                local t = pcm:GetCameraRotation()
                p = string.format("%.3f", t.Pitch)
                y = string.format("%.3f", t.Yaw)
            end)
            log(string.format("hb camPitch=%s camYaw=%s state=%s", p, y, tostring(last_enabled)))
        end
    elseif tick_n % 50 == 1 then
        log("WARN SPPlayerCameraManager not found")
    end

    -- 2) freeze player input while freecam is enabled (replaces global keyboard hook)
    local enabled = read_state()
    if enabled ~= nil then
        local want = (enabled == "1")
        local pc = get_pc()
        local pc_valid = (pc and pc:IsValid())
        local pc_addr = nil
        if pc_valid then
            pcall(function() pc_addr = pc:GetAddress() end)
        end
        if enabled ~= last_enabled or (want and pc_addr ~= nil and pc_addr ~= last_blocked_pc) then
            if want then
                if apply_input_block(pc, true) then
                    last_enabled = enabled
                    last_blocked_pc = pc_addr
                    log("freecam state=1 input_block_api=ok (lua)")
                end
            else
                apply_input_block(pc, false)
                last_enabled = enabled
                last_blocked_pc = nil
                log("freecam state=0 input_block_api=released (lua)")
            end
        end
    end

    -- 2.5) anti_dither runtime state (DLL toggles with key_dither; syncs anti_dither from ini)
    local dstate = read_dither_state()
    if dstate ~= nil and dstate ~= anti_dither_on then
        anti_dither_on = dstate
        log("anti_dither=" .. (anti_dither_on and "1" or "0"))
    end

    -- 3) anti-dither (switchable via anti_dither=1/0 in freecam.ini, default on)
    local cgs = get_cgs()
    if cgs and cgs:IsValid() then
        if anti_dither_on == false then
            if not dither_off_applied then
                dither_off_applied = true
                local ok = true
                for r = 0, 7 do
                    if not pcall(function() cgs:SetIgnoreDither(false, r) end) then ok = false end
                end
                if not ok then warn_once("dither", "SetIgnoreDither(false) failed") end
                log("anti_dither released")
            end
        else
            dither_off_applied = false
            local any_ok = false
            for r = 0, 7 do
                if pcall(function() cgs:SetIgnoreDither(true, r) end) then any_ok = true end
            end
            if not any_ok then warn_once("dither", "SetIgnoreDither failed (anti-dither inactive)") end
        end
    elseif tick_n % 50 == 2 then
        log("WARN SPCameraGameSystem not found (anti-dither inactive)")
    end

    return false
end

LoopAsync(100, tick)
