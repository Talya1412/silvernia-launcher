async function copyText(text) {
  if (typeof text !== "string" || !text || text.includes("\0")) return false;
  try {
    const r = await window.silver?.clipboardWrite?.(text);
    if (r?.ok) return true;
  } catch {
  }
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
  }
  try {
    const el = document.createElement("textarea");
    el.value = text;
    el.style.position = "fixed";
    el.style.opacity = "0";
    document.body.appendChild(el);
    const previous = document.activeElement;
    try {
      el.select();
      return document.execCommand("copy");
    } finally {
      el.remove();
      try {
        if (previous?.isConnected) previous.focus?.({ preventScroll: true });
      } catch {
      }
    }
  } catch {
    return false;
  }
}
