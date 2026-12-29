import { onceEol } from './anchors.mjs';

// Preview.5 — compact in-tab navigation for the very long Mod Tools page.
// The component is stringified verbatim into the packed renderer. It discovers
// only panels that actually rendered, so a missing or conditional panel never
// leaves a dead shortcut behind.
function SpToolsNav$ember() {
  const R = reactExports;
  const jx = jsxRuntimeExports;
  const lang = useStore((s) => s.lang);
  const navRef = R.useRef(null);
  const [items, setItems] = R.useState([]);
  const specs = R.useMemo(() => [
    { id: 'notebook', markers: ['.ember-notebook-bar'], ens: ['NOTES'] },
    { id: 'review', markers: ['.sp-reviews'], ens: [] },
    { id: 'packs', markers: ['.sp-pack-import'], ens: ['PAK'] },
    { id: 'assistant', markers: ['.silver-assistant'], ens: [] },
    { id: 'spf', markers: ['.ember-spf-status'], ens: ['SPF'] },
    { id: 'bisect', markers: ['.ember-bisect-banner', '.ember-bisect-active', '.ember-bisect-done'], ens: ['BISECT'] },
    { id: 'loader', markers: ['.sp-loader-health', '.ember-loader-health'], ens: ['LOADER'] },
    { id: 'backup', markers: ['.sp-restore-mod-panel'], ens: [] },
  ], []);

  function visible(panel) {
    if (!panel || panel.hidden || panel.closest('[hidden]')) return false;
    const style = window.getComputedStyle ? window.getComputedStyle(panel) : null;
    return !style || (style.display !== 'none' && style.visibility !== 'hidden');
  }
  function panelFor(scope, spec) {
    const own = (node) => node?.closest('.gpanel, .sp-restore-mod-panel');
    for (const selector of spec.markers) {
      for (const node of scope.querySelectorAll(selector)) {
        const panel = own(node);
        if (panel && scope.contains(panel) && visible(panel)) return panel;
      }
    }
    if (spec.ens.length || spec.title) {
      for (const panel of scope.querySelectorAll('.gpanel')) {
        if (!visible(panel)) continue;
        const en = panel.querySelector('.gpanel-head .en')?.textContent?.trim().toUpperCase();
        if (en && spec.ens.includes(en)) return panel;
        const title = panel.querySelector('.gpanel-head .gtitle-text')?.textContent?.trim();
        if (spec.title && title && spec.title.test(title)) return panel;
      }
    }
    return null;
  }
  function locate(id) {
    const scope = navRef.current?.parentElement;
    const spec = specs.find((item) => item.id === id);
    return scope && spec ? panelFor(scope, spec) : null;
  }

  const scan = R.useCallback(() => {
    const scope = navRef.current?.parentElement;
    if (!scope) return;
    const found = [];
    const panels = new Set();
    for (const spec of specs) {
      const panel = panelFor(scope, spec);
      if (!panel || panels.has(panel)) continue;
      panels.add(panel);
      if (!panel.id) panel.id = 'sp-tools-panel-' + spec.id;
      if (!panel.classList.contains('sp-tools-target')) panel.classList.add('sp-tools-target');
      if (!panel.classList.contains('sp-tools-target-' + spec.id)) panel.classList.add('sp-tools-target-' + spec.id);
      if (panel.getAttribute('data-sp-tools-target') !== spec.id) panel.setAttribute('data-sp-tools-target', spec.id);
      found.push({ id: spec.id, controls: panel.id });
    }
    setItems((prev) => {
      const same = prev.length === found.length && prev.every((item, i) => item.id === found[i].id && item.controls === found[i].controls);
      return same ? prev : found;
    });
  }, [specs]);

  R.useLayoutEffect(() => {
    scan();
    const scope = navRef.current?.parentElement;
    if (!scope || typeof MutationObserver !== 'function') return undefined;
    const observer = new MutationObserver(() => scan());
    observer.observe(scope, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style', 'hidden'] });
    return () => observer.disconnect();
  }, [scan]);

  function jump(id) {
    const panel = locate(id);
    if (!panel) {
      scan();
      return;
    }
    const mode = document.documentElement?.dataset?.motion;
    const media = window.matchMedia ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;
    const reduced = !!media?.matches || mode === 'reduced' || mode === 'off';
    if (!panel.hasAttribute('tabindex')) panel.setAttribute('tabindex', '-1');
    if (panel.scrollIntoView) panel.scrollIntoView({ block: 'start', inline: 'nearest', behavior: reduced ? 'auto' : 'smooth' });
    if (panel.focus) panel.focus({ preventScroll: true });
  }

  const t = (zh, vi, en) => lang === 'zh' ? zh : lang === 'vi' ? vi : en;
  const labels = {
    notebook: t('笔记', 'Sổ tay', 'Notes'),
    review: t('检查', 'Kiểm tra', 'Review'),
    packs: t('整合包', 'Gói', 'Packs'),
    assistant: t('助手', 'Trợ lý', 'Assistant'),
    spf: 'SPF',
    bisect: t('二分', 'Phân tách', 'Bisect'),
    loader: t('加载器', 'Bộ nạp', 'Loader'),
    backup: t('备份', 'Sao lưu', 'Backup'),
  };
  const caption = t('工具导航', 'Điều hướng công cụ', 'Tools navigation');
  return jx.jsxs('nav', {
    className: 'sp-tools-nav',
    'aria-label': caption,
    ref: navRef,
    children: [
      jx.jsx('span', { className: 'sp-tools-nav-label', children: caption }, 'caption'),
      ...items.map((item) => jx.jsx('button', {
        type: 'button',
        className: 'sp-tools-link',
        'aria-controls': item.controls,
        onClick: () => jump(item.id),
        children: labels[item.id],
      }, item.id)),
    ],
  });
}

export function toolsLayout(source) {
  if (source.includes('function SpToolsNav$ember(')) throw Error('Duplicate tools layout transform');
  const declaration = 'function SpModTools$ember(';
  const render = '  return jx.jsxs(jsxRuntimeExports.Fragment, { children: [';
  const withComponent = onceEol(source, declaration, `${SpToolsNav$ember.toString()}\n${declaration}`);
  return onceEol(withComponent, render, `${render}\n    jx.jsx(SpToolsNav$ember, {}, "sp-tools-nav"),`);
}
