import { onceEol } from './anchors.mjs';

// Appended inside the Ownership preflight panel. The backend owns every path;
// this control sends only the visible game identity and the exact fresh token.
const component = String.raw`
function SeparationControls$ember() {
  const jx = jsxRuntimeExports;
  const lang = useStore(s => s.lang);
  const game = useStore(s => s.status?.game?.dir);
  const t = (vi, en, zh) => lang === "zh" ? zh : lang === "en" ? en : vi;
  const [report, setReport] = reactExports.useState(null);
  const [confirmed, setConfirmed] = reactExports.useState(false);
  const busy = report === "busy";
  const call = async request => {
    setReport("busy");
    try {
      const result = await window.__TAURI__.core.invoke("ipc", { channel: "silver:separation", args: [request] });
      setReport(result || { error: "ipc" });
      setConfirmed(false);
    } catch { setReport({ error: "ipc" }); }
  };
  const preview = () => {
    if (!game || busy) return;
    void call({ action: "preview", expectedRoot: game });
  };
  const mutate = action => {
    if (!game || busy || !confirmed || !report?.ok) return;
    const token = action === "apply" ? report.applyToken : report.restoreToken;
    if (!token) return;
    void call({ action, expectedRoot: game, token });
  };
  const reasonText = reason => ({
    ready: t("Sẵn sàng sau khi xác nhận.", "Ready after confirmation.", "确认后即可执行。"),
    noVerified: t("Không có bản triển khai hoàn chỉnh khớp từng byte.", "No complete byte-identical deployments.", "没有完整且字节一致的部署。"),
    targetExists: t("Thư mục đích hoặc nguồn đã có dữ liệu; không ghi đè.", "A source or target folder already has data; nothing is overwritten.", "源或目标目录已有数据，不会覆盖。"),
    unsupportedLoader: t("Chỉ hỗ trợ loader CLASSIC nguyên bản; Hot/AutoReload bị từ chối.", "Only the unmodified CLASSIC loader is supported; Hot/AutoReload is refused.", "仅支持未修改的 CLASSIC 加载器，拒绝 Hot/AutoReload。"),
    unsupportedConfig: t("Everlight.cfg không đúng dạng Folder được hỗ trợ.", "Everlight.cfg does not have a supported Folder line.", "Everlight.cfg 的 Folder 配置不受支持。"),
    changed: t("Dữ liệu đã thay đổi; hãy quét lại.", "Data changed; scan again.", "数据已变化，请重新扫描。"),
    gameRunning: t("Hãy đóng game trước.", "Close the game first.", "请先关闭游戏。")
  })[reason] || t("Không thể tách hoặc khôi phục trong trạng thái hiện tại.", "Cannot migrate or restore in the current state.", "当前状态无法迁移或恢复。");
  return jx.jsxs("section", { className: "sp-separation", children: [
    jx.jsx("div", { className: "sp-separation-head", children: [
      jx.jsx("strong", { children: t("Thư mục mod riêng", "Separate mod folder", "独立模组目录") }),
      jx.jsx(Btn$1, { size: "sm", variant: "ghost", disabled: busy || !game, onClick: preview,
        children: busy ? t("Đang kiểm tra…", "Checking…", "正在检查…") : t("Kiểm tra tách thư mục", "Check separation", "检查目录分离") })
    ] }),
    jx.jsxs("p", { className: "dim", children: [
      t("Giới hạn: chỉ CLASSIC loader đã xác minh, không vá DLL, không hỗ trợ Hot/AutoReload. Chỉ các bản triển khai hoàn chỉnh khớp từng byte với thư viện mới được chuyển; nội dung đã sửa, lạ hoặc không đọc được sẽ ở lại. Game phải đóng. Khôi phục chỉ di chuyển các mục trong biên lai và không xóa dữ liệu ngoài.",
        "Limits: verified CLASSIC loader only, no DLL patching, no Hot/AutoReload. Only complete deployments byte-matched to the library migrate; changed, foreign or unreadable content stays behind. The game must be closed. Restore moves only receipt entries and never deletes foreign data.",
        "限制：仅支持已验证的 CLASSIC 加载器，不修补 DLL，不支持 Hot/AutoReload。仅迁移与模组库完整且字节一致的部署；已修改、外来或不可读内容会保留。游戏必须关闭。恢复只移动回执条目，绝不删除外来数据。")
    ] }),
    report && report !== "busy" && jx.jsxs("div", { role: "status", children: [
      !report.ok && jx.jsx("p", { children: t("Yêu cầu bị từ chối an toàn. Quét lại nếu vừa thay đổi mod hoặc game.", "The request was refused safely. Scan again if mods or the game changed.", "请求已安全拒绝。如刚修改模组或游戏，请重新扫描。") }),
      report.ok && jx.jsx("p", { children: reasonText(report.reason) }),
      report.ok && report.counts && jx.jsx("p", { className: "dim", children:
        t("Khớp xác minh", "Verified", "已验证") + ": " + (report.counts.verified || 0) +
        (report.counts.changed ? " · " + t("Khác nội dung", "Changed", "内容不同") + ": " + report.counts.changed : "") +
        (report.counts.invalid ? " · " + t("Không hợp lệ", "Invalid", "无效") + ": " + report.counts.invalid : "") +
        (report.counts.unreadable ? " · " + t("Không đọc được", "Unreadable", "不可读") + ": " + report.counts.unreadable : "") }),
      (report.canApply || report.canRestore) && jx.jsxs("label", { className: "sp-separation-confirm", children: [
        jx.jsx("input", { type: "checkbox", checked: confirmed, onChange: e => setConfirmed(!!e.target?.checked) }),
        jx.jsx("span", { children: t("Tôi đã đọc giới hạn và muốn thực hiện đúng một lần.", "I read the limits and want to run this once.", "我已阅读限制，并确认只执行一次。") })
      ] }),
      report.canApply && jx.jsx(Btn$1, { size: "sm", disabled: busy || !confirmed, onClick: () => mutate("apply"),
        children: t("Tách sang SilverniaMods", "Move to SilverniaMods", "迁移到 SilverniaMods") }),
      report.canRestore && jx.jsx(Btn$1, { size: "sm", disabled: busy || !confirmed, onClick: () => mutate("restore"),
        children: t("Khôi phục thư mục loader gốc", "Restore original loader folder", "恢复原始加载器目录") }),
      report.applied && jx.jsx("p", { children: t("Đã tách xong. Quét lại trước thao tác tiếp theo.", "Separation complete. Scan again before further actions.", "分离完成。后续操作前请重新扫描。") }),
      report.restored && jx.jsx("p", { children: t("Đã khôi phục xong.", "Restore complete.", "恢复完成。") })
    ] })
  ] });
}

`;

const insertionAnchor = 'function FolderPresence$ember() {';
const statusAnchor = 'jx.jsx("div", { role: "status", children: !report || busy ? null : !report.ok ?';

export function separationPanel(source) {
  let out = onceEol(source, insertionAnchor, component + insertionAnchor);
  return onceEol(out, statusAnchor, 'jx.jsx(SeparationControls$ember, {}),\n    ' + statusAnchor);
}
