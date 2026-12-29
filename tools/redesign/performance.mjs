import { onceEol } from './anchors.mjs';

// preview.3 already gates the actual scenery image on visibility, motion
// preferences, the live switch and Home. Let that image own the live request.
export function performancePass(source) {
  let s = onceEol(source, `    preload2(staticWallpaper);
    preload2(liveWallpaper);`, '    preload2(staticWallpaper);');
  s = onceEol(s, 'const animated = livePref && allowed;', `const [liveFailed, setLiveFailed] = reactExports.useState(false);
  const animated = livePref && allowed && !liveFailed;`);
  const src = 'src: isHome && animated ? liveWallpaper : staticWallpaper,';
  s = onceEol(s, src, `${src}
            onError: isHome && animated ? () => setLiveFailed(true) : void 0,`);

  // Avoid setting inherited custom properties every frame at rest. The
  // first frame after each activation also resets any old parallax offset.
  s = onceEol(s, `    let smoothX = 0;
    let smoothY = 0;`, `    let smoothX = 0;
    let smoothY = 0;
    let lastX, lastY;`);
  s = onceEol(s, `      stage.style.setProperty("--parallax-x", \`\${smoothX.toFixed(2)}px\`);
      stage.style.setProperty("--parallax-y", \`\${smoothY.toFixed(2)}px\`);`, `      const x = smoothX.toFixed(2);
      const y = smoothY.toFixed(2);
      if (x !== lastX) stage.style.setProperty("--parallax-x", x + "px");
      if (y !== lastY) stage.style.setProperty("--parallax-y", y + "px");
      lastX = x;
      lastY = y;`);

  // Startup already refreshes. Suspend the poll when hidden and coalesce
  // visibility/focus bursts on restore without touching overlay checks.
  s = onceEol(s, `    const onVisible = () => {
      if (!document.hidden) refreshGame();
    };
    const timer = window.setInterval(() => {
      if (!document.hidden) refreshGame();
    }, 5e3);`, `    let timer;
    let lastRefresh = -Infinity;
    const pollGame = () => {
      if (document.hidden) return;
      const now = performance.now();
      if (now - lastRefresh < 250) return;
      lastRefresh = now;
      refreshGame();
    };
    const schedulePoll = () => {
      window.clearInterval(timer);
      timer = document.hidden ? void 0 : window.setInterval(pollGame, 5e3);
    };
    const onVisible = () => {
      schedulePoll();
      pollGame();
    };
    schedulePoll();`);

  // Fixed-size list slots can defer offscreen fetch/decode to the webview.
  // Leave the existing keys, drag props and modal/zoom images alone.
  const preview = 'className: "mod-card-art sw-preview", src: mod.preview,';
  s = onceEol(s, preview, `${preview} loading: mod === selected ? "eager" : "lazy", decoding: "async",`);
  for (const anchor of [
    'className: "mod-card-art mod-card-cover", src: card.cover,',
    'src: matchedChar.avatarUrl, alt: ""',
    'src: character.avatar, alt: "", draggable: false',
    'src: thumbs[thumbKey(it)], alt: it.name, style:'
  ]) {
    s = onceEol(s, anchor, `loading: "lazy", decoding: "async", ${anchor}`);
  }
  return s;
}
