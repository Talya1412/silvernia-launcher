// Junction integration smoke — real NTFS junctions (mklink /J) against the
// silvernia-mods CLI. The policy matrix itself (detection, ancestor walk,
// trusted roots) is unit-tested in crates/silvernia-core/src/mods/tests.rs;
// this harness proves the CLI end-to-end behavior on real junctions:
//  - junctioned entries in the library never crash or hang a scan
//  - comma/space/Vietnamese mod names round-trip
//  - regular directories are unaffected
// Run: node tools/contract/junction-tests.cjs <path-to-silvernia-mods.exe>
const fs = require('fs');
const path = require('path');
const cp = require('child_process');
const os = require('os');

const BIN = process.argv[2];
if (!BIN || !fs.existsSync(BIN)) {
  console.error('usage: node junction-tests.cjs <silvernia-mods.exe>');
  process.exit(2);
}

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'sln-jtest-'));
let failures = 0;
function ok(cond, msg) {
  if (cond) console.log('PASS ' + msg);
  else { console.error('FAIL ' + msg); failures++; }
}
function mklinkJ(link, target) {
  cp.execSync(`cmd /c mklink /J "${link}" "${target}"`, { stdio: 'pipe' });
}
function rmJunction(link) {
  try { fs.rmdirSync(link); } catch {}
}
function runCli(args, env) {
  const r = cp.spawnSync(BIN, args, { encoding: 'utf8', timeout: 30000, env: env || process.env });
  return { code: r.status, stdout: r.stdout || '', stderr: r.stderr || '' };
}
function seedGame(dir) {
  fs.mkdirSync(path.join(dir, 'Game/Binaries/Win64'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'Game/Binaries/Win64/Game.exe'), 'x');
}
// the library is a SIBLING of the game dir named "<game>.ToolboxMods"
function seedLibrary(gameDir) {
  return gameDir + '.ToolboxMods';
}

try {
  // T1: junctioned mod entry inside the library — scan must not crash/hang,
  // and a junction planted in the tree is never followed into a cycle.
  {
    const g1 = path.join(root, 'game1');
    seedGame(g1);
    const lib = seedLibrary(g1);
    fs.mkdirSync(lib, { recursive: true });
    fs.mkdirSync(path.join(lib, 'RealMod'), { recursive: true });
    fs.writeFileSync(path.join(lib, 'RealMod', 'mod.lua'), '-- x');
    const outside = path.join(root, 'outside');
    fs.mkdirSync(outside);
    mklinkJ(path.join(lib, 'PlantedJunction'), outside);
    const r = runCli(['list', '--game-dir', g1]);
    ok(r.code === 0, 'T1 list with planted junction exits clean (code=' + r.code + ')');
    ok(r.stdout.includes('RealMod'), 'T1 real mod still listed');
    rmJunction(path.join(lib, 'PlantedJunction'));
  }

  // T2: comma + space + Vietnamese mod name round-trips through scan
  {
    const g2 = path.join(root, 'game2');
    seedGame(g2);
    const lib = seedLibrary(g2);
    fs.mkdirSync(path.join(lib, 'Của tôi, test mod'), { recursive: true });
    fs.writeFileSync(path.join(lib, 'Của tôi, test mod', 'mod.lua'), '-- x');
    const r = runCli(['list', '--game-dir', g2]);
    ok(r.code === 0 && r.stdout.includes('Của tôi'), 'T2 comma+Vietnamese mod name scans');
  }

  // T3: cloud-like/regular dirs unaffected
  {
    const g3 = path.join(root, 'game3');
    seedGame(g3);
    fs.mkdirSync(path.join(g3, 'OneDrive — Personal'), { recursive: true });
    const r = runCli(['list', '--game-dir', g3]);
    ok(r.code === 0, 'T3 cloud-like regular dir unaffected');
  }
} catch (e) {
  console.error('harness error: ' + (e && e.message));
  failures++;
} finally {
  for (const ent of fs.readdirSync(root, { withFileTypes: true })) {
    try {
      const p = path.join(root, ent.name);
      if (fs.lstatSync(p).isSymbolicLink()) fs.rmdirSync(p);
    } catch {}
  }
  try { fs.rmSync(root, { recursive: true, force: true }); } catch {}
}
process.exit(failures ? 1 : 0);
