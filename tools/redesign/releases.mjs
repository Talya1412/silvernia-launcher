import { onceEol } from './anchors.mjs';

// The Silver page mounts SilverniaAutoUpdatePanel, not the upstream
// SilverAppUpdate. Keep the existing preload API and download progress hooks.
export function releases(source) {
  const replace = (a, b) => { source = onceEol(source, a, b); };
  const before = (anchor, text) => replace(anchor, text + '\n' + anchor);
  replace('  const curVer = status?.version?.replace(/\\.0$/, "") || "1.7.6.11";', `  const curVer = status?.version || info?.currentVersion || "—";
  const [saving, setSaving] = reactExports.useState(true);
  const trRelease = (zh, vi, en) => lang === "zh" ? zh : lang === "vi" ? vi : en;
  const channel = prefs.channel === "preview" ? "preview" : "stable";
  const locked = checking || downloading || saving;`);
  replace(`    const r = await window.silver?.appUpdatePrefsSet?.(patch);
    if (r?.ok && r.value) setPrefs(r.value);`, `    if (locked) return;
    setSaving(true);
    try {
      const r = await window.silver.appUpdatePrefsSet(patch);
      if (!r?.ok || !r.value || (patch.channel && (r.value.channel || "stable") !== patch.channel)) throw Error();
      setPrefs(r.value);
      setErr("");
      if (patch.channel) {
        setInfo(null);
        setProgress(null);
        useStore$1.setState({ updateInfo: null, updateReadyVersion: null });
      }
    } catch {
      setErr(trRelease("无法保存更新设置。", "Không thể lưu cài đặt cập nhật.", "Could not save update preferences."));
    } finally { setSaving(false); }`);
  replace(`    }).catch(() => {});
    return () => { off?.(); };
  }, []);

  const badge = info?.ready`, `    }).catch(() => {}).finally(() => setSaving(false));
    return () => { off?.(); };
  }, []);

  const badge = info?.ready`);
  replace('disabled: checking || downloading, onClick: () => void check(false)', 'disabled: locked, onClick: () => void check(false)');
  replace('disabled: downloading, onClick: () => void download()', 'disabled: locked, onClick: () => void download()');
  replace('variant: "gold", onClick: () => void apply(), children:', 'variant: "gold", disabled: locked, onClick: () => void apply(), children:');
  for (const field of ['autoCheck', 'autoDownload']) {
    replace(`checked: prefs.${field},`, `disabled: locked, checked: prefs.${field},`);
  }
  before('      err && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-upd-err", children: err }),',
`      jsxRuntimeExports.jsx(Row$1, {
        title: trRelease("更新频道", "Kênh cập nhật", "Release channel"),
        hint: trRelease("预览版可能不稳定。切换后请重新检查，不会降级。", "Bản xem trước có thể chưa ổn định. Kiểm tra lại sau khi đổi kênh; không hạ phiên bản.", "Preview builds may be unstable. Check again after switching. No downgrades."),
        children: jsxRuntimeExports.jsx("select", {
          className: "sp-release-channel", value: channel, disabled: locked,
          "aria-label": trRelease("更新频道", "Kênh cập nhật", "Release channel"),
          onChange: (e) => void setPref({ channel: e.target.value }),
          children: [
            jsxRuntimeExports.jsx("option", { value: "stable", children: trRelease("正式版", "Ổn định", "Stable") }, "stable"),
            jsxRuntimeExports.jsx("option", { value: "preview", children: trRelease("包含预览版", "Gồm bản xem trước", "Include previews") }, "preview")
          ]
        })
      }),`);
  replace('hint: t2("仅查询 Talya1412/silvernia-launcher 最新正式版，不下载也不修改原文件。", "Chỉ kiểm tra bản phát hành mới nhất từ Talya1412/silvernia-launcher.")',
    'hint: trRelease("检查所选频道的最新版本。", "Kiểm tra phiên bản mới nhất trên kênh đã chọn.", "Check the selected channel for newer releases.")');
  replace('text: t2("已是最新", "Đã mới nhất")', 'text: trRelease("此频道没有更新", "Kênh này không có bản mới hơn", "No newer release on this channel")');

  // Local manifests remain visible without a remote offer. Only the catalogue
  // can establish "current"; an installed file alone does not imply that.
  const page = `function UpdatePage$1({ app } = {}) {
  const t2 = useT();
  const lang = useStore((s) => s.lang);`;
  replace(page, page + `
  const localPacks = useStore((s) => s.status?.modules) ?? [];
  const componentStatus = (here, offer) => {
    const label = (zh, vi, en) => lang === "zh" ? zh : lang === "vi" ? vi : en;
    const installed = here || offer?.state === "current" || offer?.state === "update";
    const version = here?.version || (offer?.state === "current" ? offer.version : null);
    const state = offer?.state;
    const detail = !offer ? label("未检查", "Chưa kiểm tra", "Not checked")
      : state === "current" ? label("已是最新", "Đã cập nhật", "Up to date")
      : state === "update" ? label("有更新", "Có bản mới", "Update available") + " → v" + offer.version
      : state === "needs-app" ? label("请先更新启动器", "Cần cập nhật launcher", "Update launcher first")
      : "";
    return jsxRuntimeExports.jsx("span", { className: "sp-component-state", "data-state": state,
      children: [installed ? label("已安装", "Đã cài", "Installed") : label("未安装", "Chưa cài", "Not installed"),
        version ? " v" + version : "", detail ? " · " + detail : ""]
    });
  };`);
  before('            (catalog2?.offers ?? []).map((offer) => {\n              const isUpdate = offer.state === "update";',
`            localPacks.filter((pack) => !catalog2?.offers.some((o) => o.id === pack.id)).map((pack) => {
              const name = MODULE_NAMES$1[pack.id];
              return jsxRuntimeExports.jsxs("div", { className: "gpu-pack-card", children: [
                jsxRuntimeExports.jsx("strong", { children: name ? t2(name.zh, name.en) : pack.id }),
                componentStatus(pack)
              ] }, pack.id);
            }),
            !filterOffer && filterStatus?.pack && jsxRuntimeExports.jsxs("div", { className: "gpu-pack-card", children: [
              jsxRuntimeExports.jsx("strong", { children: t2("ReShade 滤镜包（独立组件）", "Gói bộ lọc ReShade") }),
              componentStatus(filterStatus.pack)
            ] }),`);
  before('                    offer.notes && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "lead small", children: offer.notes }),',
    '                    componentStatus(localPacks.find((pack) => pack.id === offer.id), offer),');
  replace('filterStatus?.pack ? (lang === "zh" ? `当前本地版本：v${filterStatus.pack.version}` : lang === "vi" ? `Đang cài: v${filterStatus.pack.version}` : `Installed: v${filterStatus.pack.version}`) : t2("尚未安装滤镜预设包", "Chưa cài")',
    'componentStatus(filterStatus?.pack, filterOffer)');
  return source;
}
