import { onceEol } from './anchors.mjs';

const panel = 'function PakPanel({ mod, cards, label, disabled, busy: busy2, hotReload, onToggle, onOpen, onRemove, onAssign, onRename, onNote, onSetPriority }) {';
const row = '        mod.name + ":" + (mod.note ?? "")\n      ) }),';

function CameraKeys$ember({ mod, locked }) {
  const t = useT();
  const h = reactExports.createElement;
  const [data, setData] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState(false);
  const [error, setError] = reactExports.useState(null);
  const seq = reactExports.useRef(0);
  const messages = {
    unsupported: t("仅支持原版 Camera+ 6.19.0 Aurora。", "Chỉ hỗ trợ Camera+ 6.19.0 Aurora nguyên bản."),
    invalid: t("请检查 Saved 中的 Camera+ 文本配置或备份。", "Kiểm tra tệp cấu hình Camera+ và bản sao lưu trong Saved."),
    unsafe: t("路径不安全，无法访问。", "Đường dẫn không an toàn."),
    running: t("请先退出游戏。", "Hãy thoát game trước."),
    stale: t("配置已改变，请刷新。", "Cấu hình đã thay đổi. Hãy tải lại."),
    rollback: t("未能完全还原，请检查备份。", "Không thể khôi phục toàn bộ. Hãy kiểm tra bản sao lưu."),
    io: t("无法读写 Camera+ 设置。", "Không thể đọc hoặc ghi cấu hình Camera+.")
  };
  async function send(action, changes) {
    const id = ++seq.current;
    setBusy(true);
    setError(null);
    try {
      const req = { action, name: mod.name, folder: mod.folder ?? "", ...changes };
      if (action !== "read") req.expected = data.expected;
      const result = await window.__TAURI__.core.invoke("ipc", { channel: "silver:camera", args: [req] });
      if (id !== seq.current) return;
      const value = result?.value ?? result;
      if (!value?.ok || !value.keys) {
        setData(null);
        setError(value?.code || "io");
      } else setData(value);
    } catch {
      if (id === seq.current) setError("io");
    } finally {
      if (id === seq.current) setBusy(false);
    }
  }
  reactExports.useEffect(() => {
    send("read");
    return () => { ++seq.current; };
  }, []);
  const labels = [t("菜单", "Menu"), t("切换肩位", "Đổi vai"), t("室内镜头", "Góc nhìn trong nhà")];
  const disabled = busy || locked || !!error;
  return h("section", { className: "sn-camera", "aria-busy": busy },
    h("strong", null, t("Camera+ 快捷键", "Phím tắt Camera+")),
    h("button", { type: "button", disabled: busy, onClick: () => send("read") }, t("刷新", "Tải lại")),
    error && h("small", { role: "alert" }, messages[error] || messages.io),
    data && ["menu", "shoulder", "indoor"].map((field, i) =>
      h("label", { key: field }, labels[i],
        h("select", { disabled, value: data.keys[i], onChange: e => send("save", { field, key: e.target.value }) },
          data.options[i].map(key => h("option", {
            key, value: key, disabled: key !== "None" && data.keys.some((k, j) => i !== j && k === key)
          }, key === "None" ? t("未绑定", "Chưa gán") : key))))),
    data && h("small", null, t(
      "退出游戏后修改。自动保存到 Saved，下次启动生效。仅修改文本；导航键保留默认值，不修改 PAK。",
      "Thoát game trước khi đổi. Tự lưu vào Saved và áp dụng lần mở sau. Chỉ sửa tệp văn bản, giữ nguyên phím điều hướng và PAK.")),
    data && h("button", { type: "button", disabled, onClick: () => send("reset") }, t("恢复三个默认键", "Đặt lại 3 phím"))
  );
}

export function cameraPanel(source) {
  const out = onceEol(source, panel, CameraKeys$ember.toString() + '\n' + panel);
  return onceEol(out, row, row + `
      /^pakchunk0-CameraUnlock-WindowsClient_99_P$/i.test(mod.stem) && jsxRuntimeExports.jsx(CameraKeys$ember, { mod, locked: disabled || busy2 || running2 }, JSON.stringify([mod.folder, mod.name, mod.updatedAt])),`);
}
