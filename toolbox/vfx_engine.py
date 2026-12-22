# -*- coding: utf-8 -*-
"""Interactive Obsidian-Gold VFX & Motion Engine for Silvernia Launcher.

Pure client-side GPU-composited <canvas> + passive pointer-tracking CSS vars:
  - Ambient rising golden embers & 4-point celestial diamond star motes
  - Periodic diagonal shooting-star comet streaks
  - Click sparkle burst + expanding golden shockwave rings (extra rich on Play / gold CTAs)
  - Cursor-tracking radial glass spotlight (--sp-mx / --sp-my) on panels & cards
  - Subtle magnetic 3D perspective tilt on mod cards (.sw-card)
  - Lightweight titlebar toggle pill ('✦ VFX') persisted in localStorage('sp_vfx')
  - Auto-pauses when document.hidden is true or prefers-reduced-motion is active (0% CPU in-game)
"""
from __future__ import annotations

VFX_JS = r'''
/* SP_VFX_ENGINE_V1 */
try {
  if (typeof window !== "undefined" && !window.__spVfxBooted && !window.silver?.isModOverlay) {
    window.__spVfxBooted = true;
    const reduce = () => !!(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
    let enabled = true;
    try { enabled = localStorage.getItem("sp_vfx") !== "off"; } catch {}

    const boot = () => {
      if (!document.body || document.getElementById("sp-vfx-canvas")) return;

      // Ambient drifting canvas (embers, diamond stars, shooting stars, click bursts)
      const cv = document.createElement("canvas");
      cv.id = "sp-vfx-canvas";
      cv.setAttribute("aria-hidden", "true");
      cv.style.cssText = "position:fixed;inset:0;width:100vw;height:100vh;pointer-events:none;z-index:9997;opacity:1;transition:opacity .45s ease;";
      document.body.appendChild(cv);
      const ctx = cv.getContext("2d");

      // Soft cursor glow orb riding behind cards
      const orb = document.createElement("div");
      orb.id = "sp-cursor-orb";
      orb.setAttribute("aria-hidden", "true");
      document.body.appendChild(orb);

      // Sleek topbar toggle pill so users can toggle VFX anytime
      const tog = document.createElement("button");
      tog.id = "sp-vfx-toggle";
      tog.type = "button";
      tog.title = "Bật/tắt hiệu ứng hình ảnh & chuyển động (VFX)";
      const syncBtn = () => {
        const on = enabled && !reduce();
        tog.textContent = on ? "✦ VFX" : "✧ VFX";
        tog.classList.toggle("is-off", !on);
        cv.style.opacity = on ? "1" : "0";
        orb.style.opacity = on ? "1" : "0";
        document.documentElement.classList.toggle("sp-vfx-off", !on);
      };
      tog.addEventListener("click", (ev) => {
        ev.stopPropagation();
        enabled = !enabled;
        try { localStorage.setItem("sp_vfx", enabled ? "on" : "off"); } catch {}
        syncBtn();
        if (enabled && !reduce()) spawnBurst(ev.clientX, ev.clientY, true);
      });
      document.body.appendChild(tog);
      syncBtn();

      let w = 0, h = 0, dpr = 1;
      const resize = () => {
        dpr = Math.min(window.devicePixelRatio || 1, 2);
        w = window.innerWidth;
        h = window.innerHeight;
        cv.width = Math.max(1, Math.floor(w * dpr));
        cv.height = Math.max(1, Math.floor(h * dpr));
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      };
      resize();
      window.addEventListener("resize", resize, { passive: true });

      const PAL = [
        [255, 236, 184],
        [238, 198, 114],
        [218, 174, 92],
        [255, 214, 152],
        [255, 248, 224]
      ];
      const mkMote = (randY) => {
        const col = PAL[(Math.random() * PAL.length) | 0];
        const star = Math.random() < 0.28;
        return {
          x: Math.random() * Math.max(w, 1280),
          y: randY ? Math.random() * Math.max(h, 720) : Math.max(h, 720) + 18 + Math.random() * 60,
          vx: (Math.random() - 0.5) * 0.22,
          vy: -(0.24 + Math.random() * 0.55),
          r: star ? (2.2 + Math.random() * 2.8) : (1.0 + Math.random() * 2.2),
          a: 0.22 + Math.random() * 0.55,
          ph: Math.random() * Math.PI * 2,
          sp: 0.012 + Math.random() * 0.025,
          sway: 0.18 + Math.random() * 0.32,
          star,
          col
        };
      };
      const motes = Array.from({ length: 56 }, () => mkMote(true));
      const sparks = [];
      const rings = [];
      let comet = null;
      let nextComet = performance.now() + 2600 + Math.random() * 4200;

      const drawDiamond = (x, y, r, rot, color, alpha) => {
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(rot);
        ctx.fillStyle = `rgba(${color[0]},${color[1]},${color[2]},${alpha})`;
        ctx.beginPath();
        ctx.moveTo(0, -r * 1.45);
        ctx.quadraticCurveTo(0, 0, r * 1.45, 0);
        ctx.quadraticCurveTo(0, 0, 0, r * 1.45);
        ctx.quadraticCurveTo(0, 0, -r * 1.45, 0);
        ctx.quadraticCurveTo(0, 0, 0, -r * 1.45);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      };

      const spawnBurst = (x, y, big) => {
        const count = big ? 20 : 12;
        for (let i = 0; i < count; i++) {
          const ang = (Math.PI * 2 * i) / count + (Math.random() - 0.5) * 0.45;
          const spd = (big ? 2.2 : 1.4) + Math.random() * (big ? 4.4 : 2.8);
          sparks.push({
            x, y,
            vx: Math.cos(ang) * spd,
            vy: Math.sin(ang) * spd - 0.6,
            life: 1,
            decay: 0.022 + Math.random() * 0.022,
            r: (big ? 2.4 : 1.8) + Math.random() * 2.2,
            rot: Math.random() * Math.PI,
            vr: (Math.random() - 0.5) * 0.14,
            star: Math.random() < 0.55,
            col: PAL[(Math.random() * PAL.length) | 0]
          });
        }
        rings.push({ x, y, r: 6, maxR: big ? 84 : 46, life: 1, big: !!big });
        if (big) rings.push({ x, y, r: 2, maxR: 54, life: 0.85, big: false });
      };

      // Cursor tracking (lerped orb + glass card spotlight + magnetic 3D tilt)
      let mx = w * 0.5, my = h * 0.4, ox = mx, oy = my, mvx = 0, mvy = 0;
      let lastCard = null, lastTilt = null, ptrRaf = 0;
      window.addEventListener("pointermove", (ev) => {
        const dx = ev.clientX - mx, dy = ev.clientY - my;
        mvx = Math.max(-2.5, Math.min(2.5, mvx * 0.6 + dx * 0.035));
        mvy = Math.max(-2.5, Math.min(2.5, mvy * 0.6 + dy * 0.035));
        mx = ev.clientX;
        my = ev.clientY;
        if (!enabled || reduce() || ptrRaf) return;
        ptrRaf = requestAnimationFrame(() => {
          ptrRaf = 0;
          const el = ev.target && ev.target.closest ? ev.target.closest(".gpanel,.notes,.pr-detail,.sw-card,.sp-hk-row") : null;
          if (lastCard && lastCard !== el) { lastCard.classList.remove("sp-lit"); }
          if (el) {
            const rc = el.getBoundingClientRect();
            el.style.setProperty("--sp-mx", `${(mx - rc.left).toFixed(1)}px`);
            el.style.setProperty("--sp-my", `${(my - rc.top).toFixed(1)}px`);
            el.classList.add("sp-lit");
          }
          lastCard = el;

          const card = ev.target && ev.target.closest ? ev.target.closest(".sw-card") : null;
          if (lastTilt && lastTilt !== card) { lastTilt.style.removeProperty("transform"); }
          if (card) {
            const rc = card.getBoundingClientRect();
            const px = (mx - rc.left) / Math.max(1, rc.width) - 0.5;
            const py = (my - rc.top) / Math.max(1, rc.height) - 0.5;
            card.style.transform = `perspective(820px) translateY(-4px) rotateX(${(-py * 5.2).toFixed(2)}deg) rotateY(${(px * 6.2).toFixed(2)}deg)`;
          }
          lastTilt = card;
        });
      }, { passive: true });
      window.addEventListener("pointerleave", () => {
        if (lastCard) { lastCard.classList.remove("sp-lit"); lastCard = null; }
        if (lastTilt) { lastTilt.style.removeProperty("transform"); lastTilt = null; }
      }, { passive: true });

      // Tactile sparkle burst on every button / tab / switch / keycap click
      window.addEventListener("pointerdown", (ev) => {
        if (!enabled || reduce()) return;
        if (ev.target && ev.target.closest && ev.target.closest("#sp-vfx-toggle")) return;
        const cta = ev.target && ev.target.closest ? ev.target.closest(".play-button,.pbtn.gold") : null;
        const interactive = ev.target && ev.target.closest ? ev.target.closest("button,a,[role='tab'],[role='switch'],.pr-row,.sw-card") : null;
        if (cta || interactive) spawnBurst(ev.clientX, ev.clientY, !!cta);
      }, { passive: true, capture: true });

      let raf = 0;
      const tick = (now) => {
        raf = requestAnimationFrame(tick);
        if (document.hidden || !enabled || reduce()) {
          if (ctx) ctx.clearRect(0, 0, w, h);
          return;
        }
        ctx.clearRect(0, 0, w, h);

        // Smooth ambient cursor orb
        ox += (mx - ox) * 0.085;
        oy += (my - oy) * 0.085;
        orb.style.transform = `translate3d(${(ox - 190).toFixed(1)}px,${(oy - 190).toFixed(1)}px,0)`;
        mvx *= 0.92;
        mvy *= 0.92;

        // Rising golden embers & twinkling diamond motes
        for (let i = 0; i < motes.length; i++) {
          const m = motes[i];
          m.ph += m.sp;
          m.x += m.vx + Math.sin(m.ph) * m.sway + mvx * 0.35;
          m.y += m.vy + mvy * 0.12;
          if (m.y < -28 || m.x < -30 || m.x > w + 30) {
            motes[i] = mkMote(false);
            continue;
          }
          const tw = 0.62 + 0.38 * Math.sin(m.ph * 1.9);
          const alpha = m.a * tw;
          const [r0, g0, b0] = m.col;
          const grad = ctx.createRadialGradient(m.x, m.y, 0, m.x, m.y, m.r * 4.4);
          grad.addColorStop(0, `rgba(${r0},${g0},${b0},${alpha * 0.72})`);
          grad.addColorStop(0.35, `rgba(${r0},${g0},${b0},${alpha * 0.24})`);
          grad.addColorStop(1, `rgba(${r0},${g0},${b0},0)`);
          ctx.fillStyle = grad;
          ctx.beginPath();
          ctx.arc(m.x, m.y, m.r * 4.4, 0, Math.PI * 2);
          ctx.fill();
          if (m.star) {
            drawDiamond(m.x, m.y, m.r, m.ph * 0.25, m.col, Math.min(1, alpha * 1.25));
          } else {
            ctx.fillStyle = `rgba(255,246,220,${Math.min(1, alpha * 1.2)})`;
            ctx.beginPath();
            ctx.arc(m.x, m.y, m.r * 0.62, 0, Math.PI * 2);
            ctx.fill();
          }
        }

        // Periodic pale-gold shooting star comet
        if (!comet && now >= nextComet) {
          comet = {
            x: w * (0.55 + Math.random() * 0.45),
            y: -20 + Math.random() * (h * 0.28),
            vx: -(6.8 + Math.random() * 3.8),
            vy: 2.2 + Math.random() * 1.6,
            life: 1
          };
          nextComet = now + 5200 + Math.random() * 5500;
        }
        if (comet) {
          comet.x += comet.vx;
          comet.y += comet.vy;
          comet.life -= 0.015;
          if (comet.life <= 0 || comet.x < -220 || comet.y > h + 80) {
            comet = null;
          } else {
            const tx = comet.x - comet.vx * 22, ty = comet.y - comet.vy * 22;
            const g2 = ctx.createLinearGradient(comet.x, comet.y, tx, ty);
            g2.addColorStop(0, `rgba(255,245,212,${comet.life * 0.92})`);
            g2.addColorStop(0.3, `rgba(232,190,104,${comet.life * 0.45})`);
            g2.addColorStop(1, "rgba(232,190,104,0)");
            ctx.strokeStyle = g2;
            ctx.lineWidth = 2;
            ctx.beginPath();
            ctx.moveTo(comet.x, comet.y);
            ctx.lineTo(tx, ty);
            ctx.stroke();
            drawDiamond(comet.x, comet.y, 3.2, Math.PI * 0.25, [255, 246, 214], comet.life * 0.95);
          }
        }

        // Click shockwave rings
        for (let i = rings.length - 1; i >= 0; i--) {
          const rg = rings[i];
          rg.r += (rg.maxR - rg.r) * 0.14 + 0.6;
          rg.life -= 0.036;
          if (rg.life <= 0) { rings.splice(i, 1); continue; }
          ctx.strokeStyle = `rgba(248,216,138,${rg.life * (rg.big ? 0.68 : 0.46)})`;
          ctx.lineWidth = rg.big ? 2 : 1.4;
          ctx.beginPath();
          ctx.arc(rg.x, rg.y, rg.r, 0, Math.PI * 2);
          ctx.stroke();
        }

        // Click diamond sparks
        for (let i = sparks.length - 1; i >= 0; i--) {
          const sp = sparks[i];
          sp.x += sp.vx;
          sp.y += sp.vy;
          sp.vx *= 0.94;
          sp.vy = sp.vy * 0.94 + 0.055;
          sp.rot += sp.vr;
          sp.life -= sp.decay;
          if (sp.life <= 0) { sparks.splice(i, 1); continue; }
          if (sp.star) {
            drawDiamond(sp.x, sp.y, sp.r * sp.life, sp.rot, sp.col, sp.life);
          } else {
            ctx.fillStyle = `rgba(${sp.col[0]},${sp.col[1]},${sp.col[2]},${sp.life})`;
            ctx.beginPath();
            ctx.arc(sp.x, sp.y, sp.r * 0.72 * sp.life, 0, Math.PI * 2);
            ctx.fill();
          }
        }
      };
      raf = requestAnimationFrame(tick);
      window.__spSetVfx = (on) => { enabled = !!on; try { localStorage.setItem("sp_vfx", enabled ? "on" : "off"); } catch {} syncBtn(); };
    };
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot, { once: true });
    else setTimeout(boot, 60);
  }
} catch {}
'''


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'SP_VFX_ENGINE_V1' in js:
        return js
    return js + nl + VFX_JS.replace("\n", nl)
