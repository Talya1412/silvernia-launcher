// Shared harness launcher guard. EVERY harness/probe that spawns the electron
// test copy or the rust app must go through launchHarnessApp() — it refuses to
// spawn unless the profile/userdata redirection is in place and inside the
// harness work root, so a probe can never write to the real user profile
// (%APPDATA%\SilverPalaceToolbox) or the real game tree.
//
// Background: the electron test copy honours AZUR_USERDATA only because the
// mktest patch removed the isPackaged gate; the rust app honours it in
// debug/testing builds. Either way, a launch without the variable (or pointing
// at the real profile) writes real user data. 2026-12-28 21:48 the real
// profile was written exactly this way.
const path = require('path');
const fs = require('fs');
const { spawn } = require('child_process');

const REAL_PROFILE = path.join(process.env.APPDATA || '', 'SilverPalaceToolbox').toLowerCase();

function norm(p) {
  return path.resolve(String(p || '')).replace(/\//g, '\\').toLowerCase();
}

// Assert a launch environment is safe. workRoots: array of absolute directories
// the profile must live under (the harness copy/work dir). Throws on violation.
function assertSafeLaunchEnv(env, workRoots, label) {
  const ud = env.AZUR_USERDATA;
  if (!ud || !String(ud).trim()) {
    throw new Error(`SAFE-LAUNCH ABORT (${label}): AZUR_USERDATA is not set — refusing to spawn without profile redirection`);
  }
  const udN = norm(ud);
  if (udN === REAL_PROFILE || udN.startsWith(REAL_PROFILE + '\\')) {
    throw new Error(`SAFE-LAUNCH ABORT (${label}): AZUR_USERDATA IS the real profile (${ud})`);
  }
  const roots = (Array.isArray(workRoots) ? workRoots : [workRoots]).map(norm).filter(Boolean);
  if (!roots.length) {
    throw new Error(`SAFE-LAUNCH ABORT (${label}): no work root provided`);
  }
  if (!roots.some((r) => udN === r || udN.startsWith(r + '\\'))) {
    throw new Error(`SAFE-LAUNCH ABORT (${label}): AZUR_USERDATA (${ud}) resolves outside the harness work root(s) ${roots.join(', ')}`);
  }
  if (!fs.existsSync(ud)) {
    fs.mkdirSync(ud, { recursive: true });
  }
  return true;
}

// spawn() wrapper — extraEnv merges into the child env; userData/workRoot(s)
// are guard inputs, the rest is passed through to spawn.
function launchHarnessApp(exe, args, opts) {
  const o = { ...(opts || {}) };
  const env = { ...(o.env || process.env) };
  if (!env.AZUR_USERDATA && o.userData) env.AZUR_USERDATA = o.userData;
  assertSafeLaunchEnv(env, o.workRoots || o.workRoot, o.label || path.basename(exe));
  delete o.userData;
  delete o.workRoot;
  delete o.workRoots;
  delete o.label;
  return spawn(exe, args || [], { ...o, env });
}

module.exports = { launchHarnessApp, assertSafeLaunchEnv };
