import { onceEol } from './anchors.mjs';

const PUBLIC_BUTTON = `function ModulusButton({ mod }) {
  const lang = useStore((s) => s.lang);
  const url = modulusPage(mod);
  if (!url) return null;
  const label = mod
    ? lang === "zh" ? "在 MODULUS 查看" : lang === "vi" ? "Xem trên MODULUS" : "View on MODULUS"
    : lang === "zh" ? "登录 MODULUS" : lang === "vi" ? "Đăng nhập MODULUS" : "Sign in to MODULUS";
  return jsxRuntimeExports.jsx("button", {
    type: "button", className: "modulus-access", title: label,
    onClick: (e) => {
      e.stopPropagation();
      openInAppSite("modulus", url);
    },
    children: label
  });
}`;

const NATIVE_BUTTON = `function ModulusButton({ mod }) {
  const lang = useStore((s) => s.lang);
  const url = modulusPage(mod);
  if (!url) return null;
  const label = mod
    ? lang === "zh" ? "在 MODULUS 查看" : lang === "vi" ? "Xem trên MODULUS" : "View on MODULUS"
    : lang === "zh" ? "浏览 MODULUS" : lang === "vi" ? "Duyệt MODULUS" : "Browse MODULUS";
  const publicButton = jsxRuntimeExports.jsx("button", {
    type: "button", className: "modulus-access", title: label,
    onClick: (e) => {
      e.stopPropagation();
      openInAppSite("modulus", url);
    },
    children: label
  });
  if (!mod) return publicButton;
  return jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
    publicButton,
    jsxRuntimeExports.jsx(NativeModulusDownload, { modId: mod.id })
  ] });
}`;

const HELPERS = `function silverModulusText(lang, zh, vi, en) {
  return lang === "zh" ? zh : lang === "vi" ? vi : en;
}

function silverModulusError(code, lang) {
  const t = (zh, vi, en) => silverModulusText(lang, zh, vi, en);
  const text = {
    state: t("会话已过期，请重新登录。", "Phiên đăng nhập đã cũ. Hãy đăng nhập lại.", "Session is stale. Sign in again."),
    stale: t("会话已过期，请重新登录。", "Phiên đăng nhập đã cũ. Hãy đăng nhập lại.", "Session is stale. Sign in again."),
    auth: t("需要重新登录。", "Cần đăng nhập lại.", "Sign in again."),
    unauthorized: t("需要重新登录。", "Cần đăng nhập lại.", "Sign in again."),
    session: t("需要重新登录。", "Cần đăng nhập lại.", "Sign in again."),
    missing: t("请输入用户名或邮箱和密码。", "Hãy nhập tên người dùng hoặc email và mật khẩu.", "Enter a username or email and password."),
    invalid: t("请检查输入内容。", "Hãy kiểm tra nội dung đã nhập.", "Check the entered details."),
    network: t("官方服务暂时不可用，请稍后重试。", "Dịch vụ chính thức tạm thời không dùng được. Hãy thử lại sau.", "The official service is unavailable. Try again later."),
    unsupported: t("账号暂无权限或此作品不支持下载。", "Tài khoản chưa có quyền hoặc tác phẩm này không hỗ trợ tải.", "The account lacks permission or this mod cannot be downloaded."),
    integrity: t("下载校验失败，已停止。", "Tệp tải không khớp kiểm tra. Đã dừng.", "Download verification failed. Stopped."),
    locked: t("已有下载正在进行。", "Đang có một lượt tải khác.", "Another download is already in progress."),
    busy: t("正在处理，请稍后重试。", "Đang bận, hãy thử lại sau.", "Busy. Try again shortly."),
    ipc: t("本地服务不可用。", "Dịch vụ cục bộ không khả dụng.", "The local service is unavailable."),
    io: t("无法保存文件。请检查磁盘空间。", "Không lưu được tệp. Hãy kiểm tra dung lượng đĩa.", "Could not save the file. Check free disk space."),
    error: t("操作失败，请重试。", "Thao tác thất bại. Hãy thử lại.", "The operation failed. Try again.")
  };
  return text[code] || text.error;
}

function silverModulusNotice(code, lang) {
  if (!code) return "";
  const t = (zh, vi, en) => silverModulusText(lang, zh, vi, en);
  const success = {
    login: t("已登录。", "Đã đăng nhập.", "Signed in."),
    logout: t("已退出。", "Đã đăng xuất.", "Signed out."),
    saved: t("已保存，等待手动检查。", "Đã lưu để kiểm tra thủ công.", "Saved for manual review."),
    download: t("已保存，等待手动检查。", "Đã lưu để kiểm tra thủ công.", "Saved for manual review."),
    cancelled: t("已取消。", "Đã hủy.", "Cancelled.")
  };
  return success[code] || silverModulusError(code, lang);
}

function silverModulusBounded(value, max) {
  if (typeof value !== "string" || !value || value.length > max) return undefined;
  for (const ch of value) if (ch.charCodeAt(0) < 32) return undefined;
  return value;
}

async function silverModulusIpc(payload) {
  try {
    const reply = await window.__TAURI__.core.invoke("ipc", { channel: "silver:modulus", args: [payload] });
    const value = reply?.value ?? reply;
    if (!value || typeof value !== "object") return { ok: false, code: "ipc" };
    if (value.ok === true) {
      const clean = { ok: true, signedIn: value.signedIn === true };
      const username = silverModulusBounded(value.username, 80);
      const savedName = silverModulusBounded(value.savedName, 180);
      const directory = silverModulusBounded(value.directory, 260);
      if (username) clean.username = username;
      if (savedName) clean.savedName = savedName;
      if (directory) clean.directory = directory;
      return clean;
    }
    const raw = typeof value.code === "string" ? value.code
      : typeof value.error === "string" ? value.error
      : typeof value.error?.code === "string" ? value.error.code : "error";
    return { ok: false, code: /^[a-z0-9_-]{1,40}$/i.test(raw) ? raw.toLowerCase() : "error" };
  } catch {
    return { ok: false, code: "ipc" };
  }
}

function useNativeModulus() {
  const [account, setAccount] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState(false);
  const [code, setCode] = reactExports.useState("");
  const generation = reactExports.useRef(0);
  const lock = reactExports.useRef(false);
  async function perform(payload) {
    if (payload.action === "cancel") {
      const result = await silverModulusIpc(payload);
      generation.current += 1;
      lock.current = false;
      setBusy(false);
      setCode(result.ok ? "cancelled" : result.code);
      return result.ok;
    }
    if (lock.current) return false;
    lock.current = true;
    setBusy(true);
    setCode("");
    const request = ++generation.current;
    try {
      const result = await silverModulusIpc(payload);
      if (request !== generation.current) return false;
      if (!result.ok) {
        if (/^(state|stale|auth|unauthorized|session)([-_]|$)/.test(result.code)) setAccount({ signedIn: false });
        setCode(result.code);
        return false;
      }
      const needsIdentity = payload.action === "login" || payload.action === "download";
      if (needsIdentity && result.signedIn !== true) {
        setAccount({ signedIn: false });
        setCode("state");
        return false;
      }
      const next = { signedIn: result.signedIn === true };
      if (result.username) next.username = result.username;
      if (result.savedName) next.savedName = result.savedName;
      if (result.directory) next.directory = result.directory;
      setAccount(payload.action === "logout" ? { signedIn: false } : next);
      if (result.savedName) setCode("saved");
      else if (["login", "logout", "download"].includes(payload.action)) setCode(payload.action);
      return true;
    } finally {
      if (request === generation.current) {
        lock.current = false;
        setBusy(false);
      }
    }
  }
  return { account, busy, code, perform, setCode };
}

function NativeModulusAccount() {
  const lang = useStore((s) => s.lang);
  const t = (zh, vi, en) => silverModulusText(lang, zh, vi, en);
  const [open, setOpen] = reactExports.useState(false);
  const [mounted, setMounted] = reactExports.useState(false);
  return jsxRuntimeExports.jsxs("span", { className: "native-modulus", children: [
    jsxRuntimeExports.jsx("button", {
      type: "button", className: "modulus-access native-modulus-toggle",
      onClick: (e) => {
        e.stopPropagation();
        setMounted(true);
        setOpen(!open);
      },
      children: open
        ? t("关闭 MODULUS", "Đóng MODULUS", "Close MODULUS")
        : t("MODULUS 账号", "Tài khoản MODULUS", "MODULUS account")
    }),
    mounted && jsxRuntimeExports.jsx(NativeModulusPanel, { hidden: !open, close: () => setOpen(false) })
  ] });
}

function NativeModulusPanel({ hidden, close }) {
  const lang = useStore((s) => s.lang);
  const t = (zh, vi, en) => silverModulusText(lang, zh, vi, en);
  const native = useNativeModulus();
  const [identifier, setIdentifier] = reactExports.useState("");
  const [password, setPassword] = reactExports.useState("");
  const account = native.account;
  const signedIn = account?.signedIn === true;
  const clearFields = () => {
    setIdentifier("");
    setPassword("");
  };
  async function submit(event) {
    event.preventDefault();
    if (native.busy) return;
    if (!identifier || !password) {
      native.setCode("missing");
      return;
    }
    const payload = { action: "login", identifier, password };
    clearFields();
    await native.perform(payload);
  }
  const action = (name) => (event) => {
    event.stopPropagation();
    if (name === "logout") clearFields();
    void native.perform({ action: name });
  };
  const status = native.busy
    ? t("正在处理…", "Đang xử lý…", "Working…")
    : silverModulusNotice(native.code, lang);
  return jsxRuntimeExports.jsxs("section", {
    className: "native-modulus-panel", hidden: hidden === true,
    onClick: (e) => e.stopPropagation(),
    "aria-label": t("MODULUS 账号", "Tài khoản MODULUS", "MODULUS account"),
    children: [
      jsxRuntimeExports.jsxs("div", { className: "native-modulus-head", children: [
        jsxRuntimeExports.jsx("strong", { children: t("MODULUS 账号", "Tài khoản MODULUS", "MODULUS account") }),
        jsxRuntimeExports.jsx("button", {
          type: "button", className: "native-modulus-close",
          "aria-label": t("关闭", "Đóng", "Close"),
          onClick: (e) => {
            e.stopPropagation();
            clearFields();
            close();
          },
          children: "×"
        })
      ] }),
      jsxRuntimeExports.jsx("p", { children: t(
        "本地登录仅在你点击后发生。签名下载会校验并保存，供你手动检查后再导入；不会自动打开或安装。",
        "Chỉ đăng nhập cục bộ khi bạn nhấn. Bản tải có chữ ký được xác minh và lưu lại để bạn tự kiểm tra trước khi nhập; không tự mở hoặc cài đặt.",
        "Local sign-in happens only when you click. Signed downloads are verified and saved for your manual review before import; they never open or install automatically."
      ) }),
      !account && jsxRuntimeExports.jsx("p", { className: "native-modulus-muted", children: t(
        "尚未检查本机登录状态。",
        "Chưa kiểm tra trạng thái đăng nhập cục bộ.",
        "Local sign-in status has not been checked."
      ) }),
      !signedIn && jsxRuntimeExports.jsxs("form", {
        className: "native-modulus-form", autoComplete: "off", onSubmit: submit,
        children: [
          jsxRuntimeExports.jsxs("label", { children: [
            jsxRuntimeExports.jsx("span", { children: t("用户名或邮箱", "Tên người dùng hoặc email", "Username or email") }),
            jsxRuntimeExports.jsx("input", {
              type: "text", value: identifier, autoComplete: "off", disabled: native.busy,
              onChange: (e) => setIdentifier(e.target.value)
            })
          ] }),
          jsxRuntimeExports.jsxs("label", { children: [
            jsxRuntimeExports.jsx("span", { children: t("密码", "Mật khẩu", "Password") }),
            jsxRuntimeExports.jsx("input", {
              type: "password", value: password, autoComplete: "off", disabled: native.busy,
              onChange: (e) => setPassword(e.target.value)
            })
          ] }),
          jsxRuntimeExports.jsx("button", {
            type: "submit", className: "modulus-access", disabled: native.busy,
            children: t("登录", "Đăng nhập", "Sign in")
          })
        ]
      }),
      signedIn && jsxRuntimeExports.jsxs("div", { className: "native-modulus-signed", children: [
        jsxRuntimeExports.jsx("strong", { children: t("已登录", "Đã đăng nhập", "Signed in") + (account.username ? ": " + account.username : "") }),
        jsxRuntimeExports.jsx("button", {
          type: "button", className: "modulus-access", disabled: native.busy, onClick: action("logout"),
          children: t("退出", "Đăng xuất", "Sign out")
        })
      ] }),
      jsxRuntimeExports.jsxs("div", { className: "native-modulus-row", children: [
        jsxRuntimeExports.jsx("button", {
          type: "button", className: "modulus-access", disabled: native.busy, onClick: action("status"),
          children: t("检查状态", "Kiểm tra trạng thái", "Check status")
        }),
        native.busy && jsxRuntimeExports.jsx("button", {
          type: "button", className: "modulus-access", onClick: action("cancel"),
          children: t("取消", "Hủy", "Cancel")
        })
      ] }),
      jsxRuntimeExports.jsx("div", { role: "status", className: "native-modulus-status", children: status }),
      account?.savedName && jsxRuntimeExports.jsxs("div", { className: "native-modulus-save", children: [
        jsxRuntimeExports.jsx("strong", { children: t("已保存供手动检查", "Đã lưu để kiểm tra thủ công", "Saved for manual review") }),
        jsxRuntimeExports.jsx("code", { children: account.savedName }),
        account.directory && jsxRuntimeExports.jsx("code", { children: account.directory }),
        jsxRuntimeExports.jsx("span", { children: t("不会自动安装或打开。", "Không tự cài đặt hoặc mở.", "It is not installed or opened automatically.") })
      ] })
    ]
  });
}

function NativeModulusDownload({ modId }) {
  const lang = useStore((s) => s.lang);
  const t = (zh, vi, en) => silverModulusText(lang, zh, vi, en);
  const native = useNativeModulus();
  if (!Number.isSafeInteger(modId) || modId <= 0) return null;
  const download = (event) => {
    event.stopPropagation();
    void native.perform({ action: "download", modId });
  };
  const cancel = (event) => {
    event.stopPropagation();
    void native.perform({ action: "cancel" });
  };
  return jsxRuntimeExports.jsxs("span", { className: "native-modulus-download", children: [
    jsxRuntimeExports.jsx("button", {
      type: "button", className: "modulus-access native-modulus-get", disabled: native.busy,
      title: t("下载签名文件，保存后手动检查", "Tải tệp có chữ ký và lưu để kiểm tra thủ công", "Download the signed file and save it for manual review"),
      onClick: download,
      children: native.busy
        ? t("下载中…", "Đang tải…", "Downloading…")
        : t("签名下载", "Tải có chữ ký", "Signed download")
    }),
    native.busy && jsxRuntimeExports.jsx("button", {
      type: "button", className: "modulus-access native-modulus-cancel", onClick: cancel,
      children: t("取消", "Hủy", "Cancel")
    }),
    jsxRuntimeExports.jsx("span", {
      role: "status", className: "native-modulus-inline",
      children: silverModulusNotice(native.code, lang)
    })
  ] });
}`;

export function nativeModulus(source) {
  let out = onceEol(source, PUBLIC_BUTTON, NATIVE_BUTTON);
  out = onceEol(out, 'function ModulusAccount() {', `${HELPERS}\nfunction ModulusAccount() {`);
  out = onceEol(out,
    '    jsxRuntimeExports.jsx(ModulusButton, {})',
    '    jsxRuntimeExports.jsx(NativeModulusAccount, {}),\n    jsxRuntimeExports.jsx(ModulusButton, {})');
  return out;
}
