import { onceEol } from './anchors.mjs';

// The existing preset API takes the complete enabled set. A saved pack switch
// must preserve every unrelated enabled mod, not replay a historical loadout.
export function packSwitch$ember(mods, bundle, on) {
  if (!mods?.items || !mods.library || mods.queue?.length || !bundle?.members?.length) return null;
  const members = new Set();
  for (const member of bundle.members) {
    const hits = mods.items.filter(m => m.name === member.name);
    if (hits.length !== 1 || hits[0].stem !== member.stem || hits[0].sizeBytes !== member.sizeBytes) return null;
    members.add(member.name);
  }
  if (members.size !== bundle.members.length) return null;
  const enabled = m => members.has(m.name) ? on : m.enabled;
  return {
    action: 'preset', library: mods.library,
    expected: mods.items.filter(m => m.enabled).map(m => m.name),
    pak: mods.items.filter(enabled).map(m => m.name)
  };
}

export function completePakSets$ember(review) {
  if (!Array.isArray(review?.sets) || review.sets.length < 2) return false;
  return review.sets.every(s => {
    const files = s?.files;
    if (!Array.isArray(files) || (files.length !== 1 && files.length !== 3)) return false;
    return files.filter(f => typeof f?.path === 'string' && f.path.toLowerCase().endsWith('.pak')).length === 1;
  });
}

export function installRequest$ember(review) {
  if (!review || typeof review.token !== 'string' || !review.token || typeof review.library !== 'string' || !review.library) return null;
  return { action: 'install', token: review.token, approved: true };
}

function SpPackImport$ember({ mods, disabled, change, ask, root }) {
  const lang = useStore(s => s.lang);
  const t = (vi, en, zh) => lang === 'zh' ? zh : lang === 'en' ? en : vi;
  const j = jsxRuntimeExports.jsx;
  const R = reactExports;
  const [busy, setBusy] = R.useState(false);
  const [review, setReview] = R.useState(null);
  const [message, setMessage] = R.useState('');
  const key = modPrefsKey(root || '') + ':pack-switches:v1:' + mods?.library;
  function load() {
    try {
      const rows = JSON.parse(localStorage.getItem(key) ?? '[]');
      if (Array.isArray(rows) && rows.every(b => typeof b.name === 'string' && Array.isArray(b.members)
        && b.members.every(m => typeof m.name === 'string' && typeof m.stem === 'string' && Number.isFinite(m.sizeBytes)))) return rows;
    } catch {}
    return null;
  }
  const [bundles, setBundles] = R.useState(load);
  const locked = busy || disabled || !mods?.library;
  const cancel = t('Hủy', 'Cancel', '取消');
  const saveError = t('Không lưu được công tắc nhóm. Các mod vẫn riêng lẻ.', 'Could not save the switch. Mods remain separate.', '组合开关未保存，仍可单独管理。');
  const failure = t('Kiểm tra tệp, tên trùng và thư viện rồi thử lại.', 'Check pack contents, duplicate names and library, then retry.', '请检查包内容、重名和模组库后重试。');
  const separateImpact = t('Mỗi bộ PAK là một mod riêng. Bạn có thể bật, tắt hoặc gỡ từng mod; đây là hành vi hiện tại và an toàn nhất.', 'Each PAK set becomes its own mod. You can enable, disable or remove them individually; this is the current, safest behavior.', '每套 PAK 都会成为独立模组，可单独启用、禁用或移除；这是当前且最稳妥的行为。');
  function save(rows) {
    if (JSON.stringify(load()) !== JSON.stringify(bundles)) throw Error();
    localStorage.setItem(key, JSON.stringify(rows));
    setBundles(rows);
  }
  async function ipc(payload) {
    const raw = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:pack-import', args: [payload] });
    if (!raw?.ok) throw Error();
    return raw.value;
  }
  async function act(task) {
    if (locked) return;
    setBusy(true);
    setMessage('');
    try { await task(); } catch { setMessage(failure); }
    finally { setBusy(false); }
  }
  async function install(combined) {
    if (!review || review.library !== mods.library) throw Error();
    const current = review;
    const payload = installRequest$ember(current);
    if (!payload) throw Error();
    setReview(null);
    const result = await ipc(payload);
    if (!Array.isArray(result?.installed) || result.installed.some(n => typeof n !== 'string')) throw Error();
    const names = result.installed;
    const total = current.sets.length;
    let note = t('Đã nhập', 'Imported', '已导入') + ` ${names.length}/${total}: ` + names.join(', ');
    if (result.failed) note += '\n' + t('Dừng tại', 'Stopped at', '停止于') + ' ' + result.failed + '. ' + failure;
    setMessage(note);
    let latest;
    try { latest = await change({ action: 'list' }); } catch {}
    if (!latest?.items || latest.library !== current.library) {
      setMessage(note + '\n' + t('Hãy tải lại danh sách.', 'Reload the mod list.', '请刷新模组列表。') + (combined ? ' ' + saveError : ''));
      return;
    }
    if (combined && !result.failed && names.length === current.sets.length) {
      try {
        const members = names.map(n => {
          const { name, stem, sizeBytes } = latest.items.find(m => m.name === n);
          return { name, stem, sizeBytes };
        });
        const bundle = { name: current.name, members };
        if (!packSwitch$ember(latest, bundle, true)) throw Error();
        save([...bundles, bundle]);
      } catch { setMessage(note + '\n' + saveError); }
    }
  }
  async function confirmInstall(combined) {
    if (!review) throw Error();
    const multiple = completePakSets$ember(review);
    if (!multiple && combined) throw Error();
    const impact = separateImpact;
    const body = [
      t('Đích:', 'Destination:', '目标：') + ' ' + review.library,
      review.sets.map(s => (s.category ? s.category + ' / ' : '') + s.name).join('\n'),
      impact,
      combined ? t('Sau khi nhập riêng, launcher sẽ lưu một công tắc nhóm để bật hoặc tắt cùng lúc.', 'After the separate import, the launcher will save a group switch that enables or disables them together.', '分别导入后，启动器会保存一个可同时启用或禁用它们的组合开关。') : ''
    ].filter(Boolean).join('\n\n');
    if (await ask({
      tone: 'question',
      title: t('Xác nhận nhập gói mod', 'Confirm mod pack import', '确认导入整合包'),
      body,
      confirm: t('Nhập ngay', 'Install now', '立即导入'),
      cancel
    }) !== 'confirm') return;
    await install(combined);
  }
  async function toggle(b, on, label) {
    const request = packSwitch$ember(mods, b, on);
    if (!request) throw Error();
    if (await ask({ tone: 'question', title: b.name, body: b.members.map(m => m.name).join('\n'), confirm: label, cancel }) !== 'confirm') return;
    const result = await change(request);
    const enabled = result?.items?.filter(m => m.enabled);
    if (!enabled || result.queued || enabled.length !== request.pak.length || enabled.some(m => !request.pak.includes(m.name))) {
      setMessage(t('Chưa xác minh được trạng thái. Kiểm tra danh sách.', 'Switch not verified. Check the mod list.', '未能确认开关状态，请检查列表。'));
    }
  }
  const button = (children, fn, block = false) => j(Btn$1, {
    size: 'sm', disabled: locked || block, onClick: () => void act(fn), children
  }, children);
  const pick = action => async () => {
    setReview(null);
    const next = await ipc({ action });
    setReview(next);
  };
  const on = t('Bật nhóm', 'Enable all', '全部启用');
  const off = t('Tắt nhóm', 'Disable all', '全部禁用');
  const multiple = completePakSets$ember(review);
  return j(Panel$1, {
    title: t('Nhập gói mod', 'Import mod pack', '导入整合包'), en: 'PAK',
    children: j('div', { className: 'sp-pack-import', children: [
      j('span', { className: 'dim', children: t('Thư mục hoặc ZIP/7Z đã tải xuống và xác minh: modulus-pack.json v1 hay nhiều bộ PAK hoàn chỉnh. Không ghi đè hoặc tự bật.', 'Folder or verified downloaded ZIP/7Z: modulus-pack.json v1 or complete PAK sets. No overwriting or auto-enable.', '文件夹或已下载并验证的 ZIP/7Z：modulus-pack.json v1 或多套完整 PAK。不覆盖、不自动启用。') }, 'hint'),
      j('div', { children: [button(t('Chọn thư mục', 'Choose folder', '选择文件夹'), pick('folder')), button('ZIP / 7Z', pick('zip'))] }, 'pick'),
      review && j('section', { children: [
        j('strong', { children: review.name }, 'name'),
        j('p', { children: review.library }, 'dest'),
        j('ol', { children: review.sets.map(s => j('li', { children: [
          j('b', { children: (s.category ? s.category + ' / ' : '') + s.name }, 'name'),
          ...s.files.map(f => j('small', { children: `${f.path} · ${f.size.toLocaleString()} B` }, f.path))
        ] }, s.name)) }, 'sets'),
        j('p', { children: t('Chỉ nhập từ nguồn tin cậy. Công tắc nhóm điều khiển các mod riêng lẻ.', 'Only import trusted files. A saved switch controls separate mods together.', '仅导入可信文件。保存组合开关可同时控制独立模组。') }, 'trust'),
        multiple && j('p', { className: 'sp-pack-mode', children: separateImpact }, 'impact'),
        button(t('Xem lại và nhập…', 'Review and install…', '检查并导入…'), () => confirmInstall(false)),
        multiple && button(t('Nhập + lưu công tắc nhóm', 'Import + save switch', '导入并保存组合开关'), () => confirmInstall(true), !bundles),
        button(cancel, () => setReview(null))
      ] }, 'review'),
      j('span', { role: 'status', children: busy ? '…' : message }, 'status'),
      !bundles && j('span', { children: saveError }, 'error'),
      ...(bundles ?? []).map((b, i) => {
        const stale = !packSwitch$ember(mods, b, true);
        return j('section', { children: [
          j('strong', { children: b.name }, 'name'),
          j('small', { children: b.members.map(m => m.name).join(', ') }, 'mods'),
          stale && j('p', { children: t('Kiểm tra lại các mod.', 'Check missing or changed members.', '请检查缺失或已变更的模组。') }, 'stale'),
          button(on, () => toggle(b, true, on), stale),
          button(off, () => toggle(b, false, off), stale),
          button(t('Bỏ công tắc', 'Forget switch', '移除开关'), () => save(bundles.filter((_, n) => n !== i)))
        ] }, 'bundle-' + i);
      })
    ] })
  });
}

export function packImport(source) {
  const fn = 'async function spfInvoke$ember(action, payload) {';
  const panel = '    // ---------------- bisect panel ----------------';
  const out = onceEol(source, fn, `${packSwitch$ember}\n${completePakSets$ember}\n${installRequest$ember}\n${SpPackImport$ember}\n${fn}`);
  return onceEol(out, panel, `    jx.jsx(SpPackImport$ember, { mods, change, root, ask, disabled: disabled || running || queued || corrupt || inRound || bisectBusy || spfBusy }, "pack:" + root + ":" + mods?.library),\n${panel}`);
}
