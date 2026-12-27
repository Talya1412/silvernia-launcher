// Offline smoke test for the packaged renderer + preload. No system clipboard writes.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
// Run after node tools/prepare-assets.mjs <appDir>.
const { chromium } = require(require.resolve('playwright-core', {
  paths: [__dirname, path.join(process.env.APPDATA || '', 'npm/node_modules/@playwright/cli')],
}));
const root = path.resolve(__dirname, '../../app/ui');
const game = 'L:\\Trò chơi\\银🌙\\SilverPalaceClient.exe';
const launcher = 'L:\\Trò chơi\\银🌙\\Launcher.exe';
const cli = 'L:\\Trò chơi\\银🌙\\silvernia-cli.exe';
const status = {
  ok: true,
  value: {
    version: '1.7.6.11', running: false, settings: {}, gpuPack: { packs: [] },
    dlss5: 'none', frameSource: 'optiscaler', opti: { installed: false },
    game: { launchVia: 'launcher', exe: game, dir: path.win32.dirname(game) },
    launcher: { exe: launcher },
  },
};
const results = {
  'sp:toolbox:status': status,
  'toolbox:status': status,
  'silver:agent-bridge-status': { ok: true, value: { enabled: false, running: false, cliPath: cli } },
};
const locales = {
  vi: ['Sao chép đường dẫn', 'Chẩn đoán', 'Không sao chép được.'],
  en: ['Copy path', 'Diagnostics', 'Could not copy.'],
  zh: ['复制路径', '诊断与日志', '无法复制。'],
};
async function check(browser, lang, [label, diagnostics, failure]) {
  const page = await browser.newPage({viewport:{width:1400,height:900}, serviceWorkers:'block'});
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.route('**/*', route => {
    const u = new URL(route.request().url());
    const file = path.resolve(root, '.' + decodeURIComponent(u.pathname));
    if (u.origin !== 'https://silvernia.test' || !file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) return route.abort();
    return route.fulfill({path:file});
  });
  await page.addInitScript(data => {
    window.copies = [];
    window.__TAURI__ = {
      event:{listen:async () => () => {}},
      window:{getCurrentWindow:() => ({onDragDropEvent:async () => () => {}})},
      core:{invoke:async (method,{channel,args}) => {
        if (channel === 'silver:clipboard-write') {
          window.copies.push(args);
          return {ok:!window.rejectCopy};
        }
        return structuredClone(data[channel] ?? {ok:false,error:{message:{en:'Fixture unavailable'}}});
      }},
    };
    Object.defineProperty(navigator,'clipboard',{value:undefined});
    document.execCommand = () => false;
  }, { ...results, 'toolbox:get-lang': lang });
  await page.goto('https://silvernia.test/index.html');
  for (const [selector, expected] of [['.h-path',game],['.sp-launcher-path',launcher]]) {
    const button = page.locator(selector + '.sp-copy-path');
    await button.waitFor();
    assert.equal(await button.getAttribute('aria-label'), label + ': ' + expected);
    await button.click();
    await button.locator('.is-done').waitFor();
    assert.deepEqual(await page.evaluate(() => window.copies.splice(0)), [[expected]]);
  }
  await page.getByText(diagnostics, {exact:true}).first().click();
  const commands = page.locator('.sp-ab-cmds button');
  await page.locator('.sp-ab-code').first().waitFor();
  assert.equal(await commands.count(), 4);
  for (const i of [0,1,2,3]) {
    const button = commands.nth(i);
    const expected = '"' + cli + '" ' + (i < 2 ? 'status --json' : 'mcp');
    await button.click();
    assert.deepEqual(await page.evaluate(() => window.copies.splice(0)), [[expected]]);
  }
  await page.evaluate(() => { window.rejectCopy = true; });
  const count = await page.locator('textarea').count();
  await commands.first().click();
  await page.getByText(failure,{exact:true}).first().waitFor();
  assert.equal(await page.locator('textarea').count(),count);
  assert(await commands.first().evaluate(el=>el === document.activeElement));
  const command = '"' + cli + '" status --json';
  assert.deepEqual(await page.evaluate(() => window.copies.splice(0)), [[command]]);
  await page.evaluate(() => { window.rejectCopy = false; });
  await page.keyboard.press('Enter');
  assert.deepEqual(await page.evaluate(() => window.copies.splice(0)), [[command]]);
  assert.deepEqual(errors, []);
  await page.close();
  console.log(lang, 'OK: game and launcher paths, CLI and MCP commands, failure toast, cleanup and focus');
}
(async () => {
  const browser = await chromium.launch({headless:true});
  try {
    for (const [lang, labels] of Object.entries(locales)) await check(browser, lang, labels);
  } finally { await browser.close(); }
})().catch(err => {console.error(err); process.exitCode=1;});
