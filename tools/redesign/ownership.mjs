import { onceEol } from './anchors.mjs';

// Keep the notebook's conditional presence warning separate from the always
// available preview. A different game must not inherit a previous report.
const anchor = 'function ModFoldersWarning$ember() {';
const runtime = String.raw`
function ModFoldersWarning$ember() {
  const jx = jsxRuntimeExports;
  const game = useStore(s => s.status?.game?.dir);
  return jx.jsxs(jx.Fragment, { children: [
    jx.jsx(FolderPresence$ember, {}, "presence:" + game),
    jx.jsx(OwnershipPreview$ember, {}, "ownership:" + game)
  ] });
}

function OwnershipPreview$ember() {
  const jx = jsxRuntimeExports;
  const lang = useStore(s => s.lang);
  const t = (vi, en, zh) => lang === "zh" ? zh : lang === "en" ? en : vi;
  const [report, setReport] = reactExports.useState(null);
  const busy = report === "busy";
  const labels = {
    verified: t("Khớp duy nhất với thư viện", "Unique library match", "唯一匹配模组库"),
    changed: t("Trùng tên, khác nội dung", "Name match, different files", "同名但文件不同"),
    unmatched: t("Không khớp thư viện", "No library match", "库中未找到匹配项"),
    ambiguous: t("Chưa xác định", "Uncertain", "无法确定"),
    invalid: t("Bộ tệp không hợp lệ", "Invalid file set", "文件组无效"),
    unreadable: t("Không đọc được hoặc có liên kết", "Unreadable or linked", "无法读取或含链接")
  };
  const scan = async () => {
    if (busy) return;
    setReport("busy");
    try {
      const result = await window.__TAURI__.core.invoke("ipc", { channel: "silver:ownership", args: [] });
      setReport(result?.ok && Array.isArray(result.rows) ? result : { error: result?.error });
    } catch { setReport({ error: "ipc" }); }
  };
  return jx.jsxs("section", { className: "ember-note-row", children: [
    jx.jsx(Btn$1, { size: "sm", variant: "ghost", disabled: busy, onClick: scan,
      children: busy ? t("Đang so sánh…", "Comparing…", "正在比对…") :
        t("Quét trước khi tách mod (chỉ đọc)", "Scan before separating mods (read only)", "分离模组前扫描（只读）") }),
    jx.jsx("p", { className: "dim", children:
      t("Chưa thể di chuyển: trình nạp chưa được cấu hình để đọc SilverniaMods.",
        "Migration unavailable: the loader is not configured to read SilverniaMods.",
        "暂时无法迁移：加载器未配置为读取 SilverniaMods。") }),
    jx.jsx("div", { role: "status", children: !report || busy ? null : !report.ok ?
      (report.error === "noGame" ? t("Hãy chọn game.", "Select a game first.", "请先选择游戏。") :
        t("Không thể quét. Kiểm tra đường dẫn thư viện.", "Scan failed. Check the library path.", "扫描失败，请检查模组库路径。")) :
      jx.jsxs(jx.Fragment, { children: [
        report.libraryIncomplete && jx.jsx("p", { children:
          t("Không đọc được toàn bộ thư viện.", "Library scan incomplete.", "模组库扫描不完整。") }),
        !report.total ? t("Không tìm thấy bộ mod.", "No mod sets found.", "未找到模组文件组。") :
          Object.entries(report.counts).map(([key, count]) => labels[key] + ": " + count).join(" · "),
        report.truncated && jx.jsx("p", { children: t("Đang hiển thị ", "Showing ", "显示 ") + report.rows.length + "/" + report.total }),
        jx.jsx("div", { style: { maxHeight: "16rem", overflow: "auto", overflowWrap: "anywhere" },
          children: report.rows.map((row, i) => jx.jsx("div", {
            children: row.root + (row.name ? "/" + row.name : "") + " — " + labels[row.status]
          }, i)) })
      ] })
    })
  ] });
}

function FolderPresence$ember() {`;

export function ownershipPanel(source) {
  return onceEol(source, anchor, runtime);
}
