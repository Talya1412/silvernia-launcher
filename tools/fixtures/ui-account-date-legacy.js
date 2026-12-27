function accountDate(value, lang) {
  if (!value || !Number.isFinite(Date.parse(value))) return "—";
  const local = /^\d{4}-\d{2}-\d{2}$/.test(value) ? value + "T00:00:00" : /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/.test(value) ? value.replace(" ", "T") + "Z" : value;
  return new Date(local).toLocaleDateString(lang === "zh" ? "zh-CN" : "vi-VN");
}
