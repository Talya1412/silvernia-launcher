import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const indexPath = path.join(root, 'app', 'ui', 'assets', 'index-BKBZt0e8.js');
const cssPath = path.join(root, 'app', 'ui', 'redesign.css');
const channels = ['silver:restore-mod', 'silver:modulus', 'silver:tasks', 'silver:transfer', 'silver:separation', 'silver:childsession'];
const styles = ['native-modulus', 'task-controls', 'child-session', 'separation', 'restore-mod', 'tools-layout'];
const count = (text, needle) => text ? text.split(needle).length - 1 : 0;
const read = (file, label, failures) => {
  try { return readFileSync(file, 'utf8'); }
  catch (error) { failures.push(`${label} is unreadable at ${file}: ${error.message}`); return ''; }
};

export function preview5Check() {
  const failures = [];
  const index = read(indexPath, 'generated renderer', failures);
  const css = read(cssPath, 'concatenated stylesheet', failures);
  for (const channel of channels) {
    const uses = count(index, `"${channel}"`) + count(index, `'${channel}'`);
    if (!uses) failures.push(`generated renderer lacks literal IPC channel ${channel}`);
  }
  for (const name of styles) {
    const sourcePath = path.join(root, 'app', 'redesign', `${name}.css`);
    const source = read(sourcePath, `${name} source stylesheet`, failures);
    if (!source) continue;
    const copies = count(css, source);
    if (copies !== 1) failures.push(`${name}.css must be concatenated exactly once in app/ui/redesign.css; found ${copies}`);
  }
  if (index) {
    const syntax = spawnSync(process.execPath, ['--input-type=module', '--check'], { input: index, encoding: 'utf8' });
    if (syntax.error) failures.push(`renderer syntax check could not start: ${syntax.error.message}`);
    else if (syntax.status !== 0) failures.push(`renderer failed node --check: ${(syntax.stderr || syntax.stdout || `exit ${syntax.status}`).trim()}`);
  }
  if (failures.length) throw new Error(`preview.5 integration check failed:\n- ${failures.join('\n- ')}`);
  return { channels: channels.length, styles: styles.length };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try { preview5Check(); console.log('preview.5 integration check passed'); }
  catch (error) { console.error(error.message); process.exitCode = 1; }
}
