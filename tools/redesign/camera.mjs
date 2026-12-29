import { onceEol } from './anchors.mjs';

const panel = 'function PakPanel({ mod, cards, label, disabled, busy: busy2, hotReload, onToggle, onOpen, onRemove, onAssign, onRename, onNote, onSetPriority }) {';
const row = '        mod.name + ":" + (mod.note ?? "")\n      ) }),';

function CameraKeys$ember({ mod, locked }) {
  const t = useT();
  const lang = useStore((s) => s.lang);
  const h = reactExports.createElement;
  const tr = (zh, vi, en) => lang === 'en' ? en : t(zh, vi);
  const [data, setData] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState(false);
  const [error, setError] = reactExports.useState(null);
  const seq = reactExports.useRef(0);
  const messages = {
    unsupported: tr("仅支持原版 Camera+ 6.19.0 Aurora，或由本工具从原版生成的键位包。", "Chỉ hỗ trợ Camera+ 6.19.0 Aurora nguyên bản hoặc gói phím do công cụ này tạo từ bản gốc.", "Only the original Camera+ 6.19.0 Aurora package, or a key package derived from it by this tool, is supported."),
    integrity: tr("Camera+ 原包或备份校验失败，未做任何修改。", "Không xác minh được gói hoặc bản sao lưu Camera+; không có thay đổi nào.", "The Camera+ package or backup failed verification; nothing was changed."),
    invalid: tr("请检查 Saved 中的 Camera+ 文本配置或备份。", "Kiểm tra tệp cấu hình Camera+ và bản sao lưu trong Saved.", "Check the Camera+ text configuration and backups in Saved."),
    unsafe: tr("路径不安全，无法访问。", "Đường dẫn không an toàn.", "The path is unsafe and cannot be accessed."),
    running: tr("请先退出游戏。", "Hãy thoát game trước.", "Exit the game first."),
    stale: tr("配置已改变，请刷新。", "Cấu hình đã thay đổi. Hãy tải lại.", "The configuration changed. Refresh it."),
    rollback: tr("未能完全还原，请检查备份。", "Không thể khôi phục toàn bộ. Hãy kiểm tra bản sao lưu.", "Rollback was incomplete. Check the backups."),
    io: tr("无法读写 Camera+ 设置。", "Không thể đọc hoặc ghi cấu hình Camera+.", "Could not read or write the Camera+ settings.")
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
      if (!value?.ok || !value.keys || !value.navigation) {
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
  const labels = [
    tr("菜单", "Menu", "Menu"),
    tr("切换肩位", "Đổi vai", "Shoulder view"),
    tr("室内镜头", "Góc nhìn trong nhà", "Indoor camera")
  ];
  const navFields = ["prevRow", "nextRow", "decrease", "increase", "prevTab", "nextTab"];
  const navLabels = [
    tr("上一项", "Mục trước", "Previous row"),
    tr("下一项", "Mục sau", "Next row"),
    tr("减少数值", "Giảm giá trị", "Decrease"),
    tr("增加数值", "Tăng giá trị", "Increase"),
    tr("上一标签页", "Thẻ trước", "Previous tab"),
    tr("下一标签页", "Thẻ sau", "Next tab")
  ];
  const disabled = busy || locked || !!error;
  const keyUsed = (key, index) => key !== "None" && data.keys.some((k, j) => index !== j && k === key);
  const navUsed = (key, index) => navFields.some((f, j) => index !== j && data.navigation[f] === key) || data.keys.includes(key);
  return h("section", { className: "sn-camera", "aria-busy": busy },
    h("strong", null, tr("Camera+ 快捷键", "Phím tắt Camera+", "Camera+ key bindings")),
    h("button", { type: "button", disabled: busy, onClick: () => send("read") }, tr("刷新", "Tải lại", "Refresh")),
    error && h("small", { role: "alert" }, messages[error] || messages.io),
    data && ["menu", "shoulder", "indoor"].map((field, i) =>
      h("label", { key: field }, labels[i],
        h("select", { disabled, value: data.keys[i], onChange: e => send("save", { field, key: e.target.value }) },
          data.options[i].map(key => h("option", {
            key, value: key, disabled: keyUsed(key, i)
          }, key === "None" ? tr("未绑定", "Chưa gán", "Unbound") : key))))),
    data && h("strong", { className: "sn-camera-nav" }, tr("菜单导航", "Điều hướng menu", "Menu navigation")),
    data && navFields.map((field, i) =>
      h("label", { key: field }, navLabels[i],
        h("select", { disabled, value: data.navigation[field], onChange: e => send("save", { field, key: e.target.value }) },
          data.navigationOptions.map(key => h("option", {
            key, value: key, disabled: navUsed(key, i)
          }, key))))),
    data && h("small", null, tr(
      "退出游戏后修改。文本键位保存到 Saved；导航键只重写 Camera+ 中已验证的明文配置区，恢复默认会还原原始 PAK。未知字节、链接和运行中的游戏都会被拒绝。",
      "Thoát game trước khi đổi. Phím văn bản lưu vào Saved; phím điều hướng chỉ ghi vùng cấu hình văn bản đã xác minh trong Camera+, và mặc định sẽ khôi phục PAK gốc. Byte lạ, liên kết hoặc game đang chạy đều bị từ chối.",
      "Exit the game before editing. Text bindings are saved in Saved; navigation bindings rewrite only the verified plain configuration region of Camera+, and defaults restore the original PAK. Unknown bytes, links and a running game are refused.")),
    data && h("button", { type: "button", disabled, onClick: () => send("reset", { scope: "all" }) }, tr("恢复默认并还原原始 PAK", "Đặt lại mặc định và khôi phục PAK gốc", "Restore defaults and original PAK"))
  );
}

export function cameraPanel(source) {
  const out = onceEol(source, panel, CameraKeys$ember.toString() + '\n' + panel);
  return onceEol(out, row, row + `
      /^pakchunk0-CameraUnlock-WindowsClient_99_P$/i.test(mod.stem) && jsxRuntimeExports.jsx(CameraKeys$ember, { mod, locked: disabled || busy2 || running2 }, JSON.stringify([mod.folder, mod.name, mod.updatedAt])),`);
}
