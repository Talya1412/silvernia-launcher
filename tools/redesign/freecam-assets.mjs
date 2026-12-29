import { createHash } from 'node:crypto';
import { lstatSync, readFileSync, writeFileSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';

// Silver Palace Toolbox 1.7.7, FreeCamDither/Scripts/main.lua. Restore
// upstream CRLF bytes even when Git has checked the source out as LF.
export function installFreecam(uiDir) {
  if (!isAbsolute(uiDir)) throw Error('Expected absolute UI path');
  const script = readFileSync(new URL('../../app/redesign/freecam.lua', import.meta.url), 'utf8').replace(/\r?\n/g, '\r\n');
  const digest = bytes => createHash('sha256').update(bytes).digest('hex');
  const expected = '6dab86d032519ce2cc69c0cece67adb3ab56ad0cb979267dc21275455b270a64';
  if (digest(script) !== expected) throw Error('Unexpected FreeCam override');
  let target = join(uiDir, '..');
  for (const part of 'resources/silver/freecam-dither/ue4ss/Mods/FreeCamDither/Scripts/main.lua'.split('/')) {
    target = join(target, part);
    if (lstatSync(target).isSymbolicLink()) throw Error('Linked FreeCam asset: ' + target);
  }
  const current = digest(readFileSync(target));
  if (current === expected) return;
  if (current !== 'ac75e8c4c802ea5954d1bf9acf116c350a6278f07604fcd999d404f9f5492d61') {
    throw Error('Unexpected FreeCam base: ' + target);
  }
  writeFileSync(target, script);
}
