"""Run with python -B toolbox/test_clipboard_paths.py (requires Node)."""
import subprocess
import unittest

import clipboard_paths as patch


class ClipboardPaths(unittest.TestCase):
    def test_repatch_updates_only_copy_and_preserves_line_endings(self):
        for nl in ("\n", "\r\n"):
            source = nl.join([
                "async function copyText(text) {}",
                "function shortDate(str) {}",
                patch.OLD_PATH, patch.OLD_LAUNCHER,
            ])
            js = patch.apply_renderer(source, nl)
            self.assertEqual(patch.apply_renderer(js, nl), js)
            old = "async function copyText(text) {}" + nl + js[js.index("async function spCopy("):]
            self.assertEqual(patch.apply_renderer(old, nl), js)
            self.assertNotIn("\n", js.replace(nl, ""))

    def test_fallbacks(self):
        subprocess.run(["node", "-"], check=True, encoding="utf-8", input=patch.COPY_HELPERS + r"""
const assert = require("node:assert/strict");
const path = "L:\\Trò chơi\\银🌙\\Launcher.exe";
let calls = [];
const window = { silver: { clipboardWrite: async text => {
  calls.push("native");
  assert.equal(text, path);
  return {ok: true};
}}};
const navigator = { clipboard: { writeText: async () => calls.push("web") }};
const document = {
  createElement: () => ({
    style: {},
    select() { calls.push(this.value); },
    remove() { calls.push("remove"); },
  }),
  body: { appendChild() { calls.push("append"); } },
  activeElement: { isConnected: true, focus() { calls.push("focus"); } },
};
(async () => {
  for (const bad of ["", null, "a\0b"]) assert.equal(await copyText(bad), false);
  assert.deepEqual(calls, []);
  assert.equal(await copyText(path), true);
  assert.deepEqual(calls, ["native"]);
  window.silver.clipboardWrite = async () => ({ok: false});
  assert.equal(await copyText(path), true);
  assert.deepEqual(calls, ["native", "web"]);
  window.silver.clipboardWrite = async () => { throw Error("busy"); };
  navigator.clipboard.writeText = async () => { throw Error("denied"); };
  for (const outcome of [true, false, "throw"]) {
    calls = [];
    document.execCommand = cmd => {
      calls.push(cmd);
      if (outcome === "throw") throw Error("unavailable");
      return outcome;
    };
    assert.equal(await copyText(path), outcome === true);
    assert.deepEqual(calls, ["append", path, "copy", "remove", "focus"]);
  }
  document.execCommand = () => true;
  document.activeElement.focus = () => { throw Error("focus failed"); };
  assert.equal(await copyText(path), true);
})().catch(e => { console.error(e); process.exitCode = 1; });
""")


if __name__ == "__main__":
    unittest.main()
