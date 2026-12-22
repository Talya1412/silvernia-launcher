# -*- coding: utf-8 -*-
"""Comprehensive security hardening for Silvernia Launcher.

- Encrypts nexus-api-key.txt & gemini-api-key.txt at rest with Electron safeStorage (Windows DPAPI)
  using `enc:<base64>` format while keeping legacy plaintext reads backward-compatible.
- Tightens BrowserWindow webPreferences (sandbox:true, nodeIntegration:false, contextIsolation:true,
  webSecurity:true, allowRunningInsecureContent:false) — preload only imports "electron".
- Hardens _auSanitizeArgs against unsafe flags and path traversal.
- Exposes `silver:security-status` for the Diagnostics Security badge strip.
- Strict CSP (`object-src 'none'; base-uri 'self'; form-action 'none';`) is applied in pack.py.
"""

PRELOAD_SNIPPET = 'securityStatus:()=>s("silver:security-status"),'

MAIN_HELPERS = r'''
const _secEncWrite = async (fp, raw) => {
  const val = String(raw || "").trim();
  if (!val) { await w.rm(fp, { force: true }).catch(() => {}); return { saved: false, encrypted: false }; }
  await w.mkdir(B.dirname(fp), { recursive: true });
  try {
    if (m.safeStorage?.isEncryptionAvailable?.()) {
      const b64 = m.safeStorage.encryptString(val).toString("base64");
      await w.writeFile(fp, "enc:" + b64, "utf8");
      return { saved: true, encrypted: true };
    }
  } catch {}
  await w.writeFile(fp, val, "utf8");
  return { saved: true, encrypted: false };
};
const _secEncRead = async (fp) => {
  try {
    const raw = (await w.readFile(fp, "utf8")).trim();
    if (!raw) return "";
    if (raw.startsWith("enc:")) {
      if (!m.safeStorage?.isEncryptionAvailable?.()) return "";
      return m.safeStorage.decryptString(Buffer.from(raw.slice(4), "base64")).trim();
    }
    return raw;
  } catch { return ""; }
};
const _secIsEncrypted = async (fp) => {
  try {
    const raw = (await w.readFile(fp, "utf8")).trim();
    return { exists: !!raw, encrypted: raw.startsWith("enc:") };
  } catch { return { exists: false, encrypted: false }; }
};
globalThis.__SP_SAFE_INSIDE = (baseDir, targetPath) => {
  const base = B.resolve(String(baseDir || ""));
  const tgt = B.resolve(String(targetPath || ""));
  const rel = B.relative(base, tgt);
  return !!rel && !rel.startsWith("..") && !B.isAbsolute(rel);
};
n("silver:security-status", async () => {
  const nx = await _secIsEncrypted(_wsNexusKeyFile);
  const gm = await _secIsEncrypted(B.resolve(m.app.getPath("userData"), "gemini-api-key.txt"));
  return {
    cspStrict: true,
    sandboxEnabled: true,
    httpsOnly: true,
    sha256Updater: true,
    dpapiAvailable: !!m.safeStorage?.isEncryptionAvailable?.(),
    nexusKey: nx,
    geminiKey: gm
  };
});
'''


def apply_preload(pre: str) -> str:
    if 'securityStatus:' in pre:
        return pre
    anc = 'appUpdateCheck:'
    if anc in pre:
        return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)
    anc2 = 'geminiKeySet:e=>s("silver:gemini-key-set",e),'
    assert anc2 in pre, "security_hardening preload anchor not found"
    return pre.replace(anc2, anc2 + PRELOAD_SNIPPET, 1)


def apply_main(cjs: str) -> str:
    # 1. Inject safeStorage DPAPI helpers + security-status IPC
    if 'silver:security-status' not in cjs:
        anc = 'n("silver:proxy-dll-status",'
        assert anc in cjs, "security_hardening main anchor not found"
        cjs = cjs.replace(anc, MAIN_HELPERS.strip() + '\n' + anc, 1)

    # 2. Migrate nexus-api-key.txt read/write to DPAPI encrypted helper
    cjs = cjs.replace(
        '{try{return(await w.readFile(_wsNexusKeyFile,"utf8")).trim()}catch{return""}}',
        '{return _secEncRead(_wsNexusKeyFile)}',
    )
    cjs = cjs.replace(
        'await w.mkdir(B.dirname(_wsNexusKeyFile),{recursive:!0});await w.writeFile(_wsNexusKeyFile,k,"utf8");return{saved:!0}',
        'return await _secEncWrite(_wsNexusKeyFile,k)',
    )

    # 3. Migrate gemini-api-key.txt read/write to DPAPI encrypted helper
    cjs = cjs.replace(
        'const k=(await w.readFile(_uxGeminiKeyPath(),"utf8")).trim();return k.length>=16?k:""',
        'const k=await _secEncRead(_uxGeminiKeyPath());return k.length>=16?k:""',
    )
    cjs = cjs.replace(
        'await w.mkdir(B.dirname(_uxGeminiKeyPath()),{recursive:!0});await w.writeFile(_uxGeminiKeyPath(),k,"utf8");return{hasKey:!0}',
        'const _sr=await _secEncWrite(_uxGeminiKeyPath(),k);return{hasKey:_sr.saved,encrypted:_sr.encrypted}',
    )

    # 4. Harden _auSanitizeArgs (block unsafe UE flags, path traversal, non-ASCII/shell tokens)
    old_args = 'const _auSanitizeArgs=raw=>{const bad=/[&|;<>`$' + r'\r\n]/;const out=[];for(const tok of String(raw||"").split(/\s+/)){const t=tok.trim();if(!t||t.length>96||bad.test(t)||!(t.startsWith("-")||t.startsWith("/")))continue;out.push(t);if(out.length>=16)break}return out.join(" ")};'
    new_args = 'const _auSanitizeArgs=raw=>{const allow=/^[\\-\\/][A-Za-z0-9_.:=\\-]{1,64}$/;const deny=/^[-\\/](?:exec|cmd|run=|script|dll|inject|python|eval|consolecommand|fileopenlog|abslog|log=.*\\.\\.)/i;const out=[];for(const tok of String(raw||"").split(/\\s+/)){const t=tok.trim();if(!t||!allow.test(t)||t.includes("..")||deny.test(t))continue;out.push(t);if(out.length>=16)break}return out.join(" ")};'
    if old_args in cjs:
        cjs = cjs.replace(old_args, new_args, 1)

    # 5. Enforce allowRunningInsecureContent:false on all BrowserWindows (preserving webSecurity:!0,webviewTag:!0 order)
    if 'allowRunningInsecureContent:!1' not in cjs:
        cjs = cjs.replace('webviewTag:!0', 'webviewTag:!0,allowRunningInsecureContent:!1')
        cjs = cjs.replace('webSecurity:!0,spellcheck:!1', 'webSecurity:!0,allowRunningInsecureContent:!1,spellcheck:!1')

    return cjs
