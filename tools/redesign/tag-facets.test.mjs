import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { onceEol } from './anchors.mjs';
import { tagFacets, noteFacets$ember } from './tag-facets.mjs';
import {
  notebookRuntime, parseNotes, serializeNotes, changeNoteTag$ember,
  noteChord$ember, noteBindings$ember, noteMatches$ember
} from './notebook.mjs';

test('v1 notes survive rename, case-insensitive merge, deletion and shortcut-only edits', () => {
  const old = { name: '__proto__', tags: ['A', 'b'], note: 'F4: old text' };
  const rows = [old, { name: 'two', tags: ['a'], note: '', shortcuts: [{ chord: 'F4', label: 'jump' }] },
    { name: 'three', tags: ['a'], note: '' }];
  const map = parseNotes(JSON.stringify(rows));
  assert.deepEqual(JSON.parse(serializeNotes(map)), rows);
  changeNoteTag$ember(map, 'a', 'B');
  assert.deepEqual(map.get(old.name).tags, ['B']);
  changeNoteTag$ember(map, 'b', '');
  assert.deepEqual([...parseNotes(serializeNotes(map))], [
    [old.name, { tags: [], note: old.note }], ['two', { tags: [], note: '', shortcuts: rows[1].shortcuts }]
  ]);
});

test('capture ignores modifiers and repeats; conflicts include every matching action, including on one mod', () => {
  for (const key of ['Control', 'Shift', 'Escape', 'Tab', 'Dead']) assert.equal(noteChord$ember({ key }), '');
  assert.equal(noteChord$ember({ key: 'b', repeat: true }), '');
  assert.equal(noteChord$ember({ key: '!', code: 'Digit1', ctrlKey: true, shiftKey: true }), 'Ctrl+Shift+1');
  assert.equal(noteChord$ember({ key: ' ', altKey: true }), 'Alt+Space');
  const chord = noteChord$ember({ key: 'f', ctrlKey: true });
  const bindings = noteBindings$ember(new Map([
    ['a', { shortcuts: [{ chord, label: 'forward' }, { chord, label: 'fly' }] }],
    ['b', { shortcuts: [{ chord: 'ctrl+f', label: 'find' }] }]
  ]));
  assert.deepEqual(bindings.get('ctrl+f').map((b) => b.label), ['forward', 'fly', 'find']);
});

test('AND requires one matching mod; workshop joins by installed name only, preserving localized labels', () => {
  const map = new Map([['pak', { tags: ['Gold', 'UI'] }], ['title', { tags: ['wrong'] }]]);
  const mods = [{ id: 1, name: 'title', tags: [{ name: '光', nameEn: 'Light', nameVi: 'Ánh sáng' }] },
    { id: 2, name: 'pak', tags: ['Gold'] }];
  const { tags, byMod } = noteFacets$ember(mods.map((mod) => ({ mod })), map, { 1: { modName: 'pak' } }, 'vi');
  assert.equal(tags.get('光'), 'Ánh sáng');
  assert.equal(tags.has('wrong'), false);
  assert.equal(noteMatches$ember([...byMod.get(mods[0])], ['光', 'ui']), true);
  assert.equal(noteMatches$ember([...byMod.get(mods[1])], ['gold', 'ui']), false);
  const local = noteFacets$ember(mods, map);
  assert.equal(noteMatches$ember([...local.byMod.get(mods[1])], ['ui', 'gold']), true);
  assert.equal(noteMatches$ember([], []), true);
});

test('injected storage sync is scoped, cleans up and never overwrites unreadable notes', () => {
  let raw = '{', writes = 0, updates = 0, cleanup;
  const listeners = new Map();
  const window = {
    addEventListener(type, fn) { listeners.set(type, fn); },
    removeEventListener(type, fn) { assert.equal(listeners.get(type), fn); listeners.delete(type); },
    dispatchEvent(event) { listeners.get(event.type)(event); }
  };
  const storage = { getItem: () => raw, setItem: (_, value) => { writes++; raw = value; } };
  const react = {
    useMemo: (fn) => fn(), useCallback: (fn) => fn, useEffect: (fn) => { cleanup = fn(); },
    useState: () => [null, () => { updates++; }]
  };
  const api = Function('reactExports', 'window', 'localStorage', 'CustomEvent', notebookRuntime +
    '\nreturn {useNotesState$ember, editNotes$ember};')(react, window, storage,
      class { constructor(type, { detail }) { Object.assign(this, { type, detail }); } });
  api.useNotesState$ember('root');
  listeners.get('storage')({ type: 'storage', key: 'other:notes:v1' });
  assert.equal(updates, 0);
  const save = () => api.editNotes$ember('root', {}, () => {}, (map) => map.set('m', { tags: [], note: 'new' }));
  assert.equal(save(), false);
  assert.equal(writes, 0);
  raw = '[]';
  assert.equal(save(), true);
  assert.equal(updates, 1);
  assert.equal(parseNotes(raw).get('m').note, 'new');
  cleanup();
  assert.equal(listeners.size, 0);
});

const bundle = new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
test('preview.3 notebook + facets parse in memory; missing/duplicate anchors fail closed', { skip: !existsSync(bundle) && 'requires generated preview.3 fixture' }, () => {
  const src = readFileSync(bundle, 'utf8').replace(/\r\n/g, '\n');
  if (src.includes('function useModFacets$ember(')) {
    assert.throws(() => tagFacets(src), /anchor drift/);
    return;
  }
  // The checked-out generated file can predate this notebook revision.
  const start = src.indexOf('function notesKeyFor(storageKey) {');
  const end = src.indexOf('function Workspace({ storageKey }) {');
  assert.ok(start > 0 && end > start);
  const input = onceEol(src, src.slice(start, end), notebookRuntime);
  for (const eol of ['\n', '\r\n']) {
    const out = tagFacets(input.replaceAll('\n', eol));
    assert.equal(out.split('matchesNoteTags: modTags$ember.matches').length, 4);
    assert.equal(out.split('modTags$ember.bar,').length, 6);
    assert.ok(out.includes('[sourceEntries$ember, modTags$ember.matches]'));
    assert.ok(out.includes('function useNoteFilter$ember('));
    const syntax = spawnSync(process.execPath, ['--input-type=module', '--check'], { input: out, encoding: 'utf8' });
    assert.equal(syntax.status, 0, syntax.stderr);
  }
  const anchor = 'const list = all.map((card) => {';
  assert.throws(() => tagFacets(input + anchor), /anchor drift/);
  assert.throws(() => tagFacets(input.replace(anchor, '')), /anchor drift/);
});
