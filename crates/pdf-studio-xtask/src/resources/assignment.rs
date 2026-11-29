pub(super) const CSS: &str = r##"/* ==========================================================================
   Assignment Maker — builds on the PDF Studio tokens in ui.css
   ========================================================================== */

.am-root {
  --am-warm: #b9541a;
  --am-warm-soft: #fcefe4;
  --am-warm-line: #f1d2b8;
  --am-sidebar-w: 340px;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  overflow: hidden;
  background: var(--canvas);
  color: var(--ink);
}
:root[data-theme="dark"] .am-root {
  --am-warm: #eba274;
  --am-warm-soft: #37241a;
  --am-warm-line: #5a3a26;
}
@media (prefers-color-scheme: dark) {
  :root:not([data-theme="light"]) .am-root {
    --am-warm: #eba274;
    --am-warm-soft: #37241a;
    --am-warm-line: #5a3a26;
  }
}
.am-root:fullscreen { height: 100dvh; }

.am-spin { animation: am-spin 0.9s linear infinite; }
@keyframes am-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .am-spin { animation-duration: 2.4s; } }

/* ---------- Toolbar ---------- */
.am-toolbar {
  position: sticky;
  top: 0;
  z-index: 20;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 16px;
  background: var(--surface);
  border-bottom: 1px solid var(--line);
}
.am-brand { display: flex; align-items: center; gap: 9px; min-width: 0; flex-shrink: 0; margin-right: 2px; }
.am-brand-text { display: flex; flex-direction: column; }
.am-brand h1 { font-size: 14.5px; font-weight: 600; letter-spacing: -0.01em; line-height: 1.2; white-space: nowrap; margin: 0; }
.am-brand p { font-size: 11.5px; color: var(--secondary); line-height: 1.2; white-space: nowrap; margin: 0; }
.am-brand-icon {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  border-radius: var(--r-md);
  background: var(--accent-soft);
  color: var(--accent);
}
.am-toolbar-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
.am-btn-group { display: inline-flex; align-items: center; gap: 2px; padding: 2px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); flex-shrink: 0; }
.am-btn-group .icon-button:disabled { opacity: 0.4; cursor: not-allowed; }

  .am-actionbar { display: flex; flex-wrap: nowrap; align-items: center; gap: 6px; padding: 8px 16px 8px 12px; margin-left: auto; flex-shrink: 0; border-left: 1px solid var(--line); }
  .am-actionbar .am-btn-group .icon-button { border: 0; border-radius: 7px; background: transparent; width: 30px; height: 30px; }
  .am-actionbar .am-btn-group .icon-button:hover:not(:disabled) { background: var(--canvas); }
  .am-actionbar .btn.secondary.btn-sm { display: inline-flex; align-items: center; gap: 6px; min-height: 36px; padding: 0 10px; border-radius: 9px; }
  .am-actionbar-icons { display: inline-flex; align-items: center; gap: 2px; margin-left: auto; }
  .am-actionbar-icons .icon-button { width: 34px; height: 34px; display: inline-flex; align-items: center; justify-content: center; }
  @media (max-width: 1280px) { .am-actionbar .btn.secondary.btn-sm span { display: none; } .am-actionbar { padding-left: 8px; padding-right: 8px; } }

  /* ---------- Body ---------- */
/* The app shell clips overflow, so the stage and sidebar each own their scroll. */
.am-body { display: flex; flex: 1; min-height: 0; overflow: hidden; align-items: stretch; }
.am-stage { flex: 1; min-width: 0; min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding: 20px 24px 64px; }
.am-sidebar {
  width: var(--am-sidebar-w);
  flex-shrink: 0;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
  border-left: 1px solid var(--line);
  background: var(--surface);
}

.am-state { max-width: 460px; margin: 80px auto; text-align: center; display: flex; flex-direction: column; gap: 8px; }
.am-state h2 { font-size: 17px; font-weight: 600; }
.am-state p { color: var(--secondary); font-size: 14px; }

.am-pages { display: flex; flex-direction: column; align-items: center; gap: 22px; max-width: 860px; margin: 0 auto; }
.am-stage-bar { display: flex; align-items: center; justify-content: space-between; gap: 12px; width: 100%; }
.am-paper-chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 32px;
  padding: 0 6px 0 11px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: border-color var(--t), box-shadow var(--t);
}
.am-paper-chip:hover { border-color: var(--line-strong); box-shadow: var(--shadow-sm); }
.am-paper-chip span { padding: 3px 9px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); font-size: 12px; }
.am-status { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; color: var(--secondary); font-variant-numeric: tabular-nums; }
.am-error { width: 100%; padding: 10px 12px; border-radius: var(--r-md); background: var(--danger-soft); color: var(--danger); font-size: 13px; }
.am-empty-hint { width: 100%; padding: 10px 12px; border: 1px dashed var(--line-strong); border-radius: var(--r-md); color: var(--secondary); font-size: 13px; text-align: center; }

/* ---------- Page canvas ---------- */
.am-page { width: 100%; display: flex; flex-direction: column; gap: 8px; }
.am-sidebar { overscroll-behavior: contain; }
.am-stage { overscroll-behavior: contain; }
.am-page-bar { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 0 2px; }
.am-page-num { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; font-weight: 600; }
.am-page-num small { font-weight: 400; color: var(--secondary); margin-left: -4px; }
.am-chip { padding: 2px 8px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); font-size: 11.5px; font-weight: 500; }
.am-page-actions { display: flex; gap: 2px; opacity: 0.7; transition: opacity var(--t); }
.am-page:hover .am-page-actions, .am-page.active .am-page-actions, .am-page-actions:focus-within { opacity: 1; }
.am-page-actions .icon-button.active { color: var(--accent); }
.am-page-frame {
  position: relative;
  width: 100%;
  overflow: hidden;
  border-radius: 4px;
  background: #fbfaf6;
  box-shadow: 0 0 0 1px var(--line), var(--shadow-md);
  transition: box-shadow var(--t);
  touch-action: pan-y;
}
.am-page.active .am-page-frame { box-shadow: 0 0 0 2px var(--accent-solid), var(--shadow-lg); }
.am-page-look { position: absolute; inset: 0; transform-origin: 50% 50%; }
  .am-canvas-host, .am-canvas-host > * { position: absolute; inset: 0; width: 100%; height: 100%; }
.am-page-canvas { display: block; width: 100%; height: 100%; }
.am-page-skeleton {
  background: linear-gradient(100deg, #f4f2ec 30%, #ecebe5 50%, #f4f2ec 70%);
  background-size: 200% 100%;
  animation: am-shimmer 1.4s ease-in-out infinite;
}
@keyframes am-shimmer { to { background-position: -200% 0; } }

.am-diagram { position: absolute; z-index: 2; cursor: grab; touch-action: none; user-select: none; }
.am-diagram:active { cursor: grabbing; }
.am-diagram img { width: 100%; height: 100%; object-fit: contain; pointer-events: none; mix-blend-mode: multiply; }
.am-diagram.selected { outline: 2px dashed var(--accent-solid); outline-offset: 2px; }
.am-diagram-handle {
  position: absolute;
  right: -8px;
  bottom: -8px;
  width: 16px;
  height: 16px;
  border: 2px solid #fff;
  border-radius: 50%;
  background: var(--accent-solid);
  box-shadow: var(--shadow-sm);
  cursor: nwse-resize;
}
.am-diagram-tools {
  position: absolute;
  left: 50%;
  top: -44px;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
  white-space: nowrap;
  cursor: default;
}
.am-diagram-tools button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 28px;
  padding: 0 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--secondary);
  font-size: 12px;
  cursor: pointer;
}
.am-diagram-tools button:hover { background: var(--muted); color: var(--ink); }
.am-diagram-tools button.active { background: var(--accent-soft); color: var(--accent); }
.am-diagram-tools input[type="range"] { width: 80px; }

/* ---------- Paper picker ---------- */
.am-picker { display: flex; flex-direction: column; gap: 16px; max-width: 920px; margin: 0 auto; }
.am-upload-hero {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  padding: 36px 24px;
  text-align: center;
  border: 1.5px dashed var(--line-strong);
  border-radius: var(--r-xl);
  background: var(--surface);
  transition: border-color var(--t), background var(--t);
}
.am-upload-hero.dragging { border-color: var(--accent-solid); background: var(--accent-soft); }
.am-upload-hero h2 { font-size: 20px; font-weight: 600; letter-spacing: -0.02em; }
.am-upload-hero p { max-width: 460px; color: var(--secondary); font-size: 14px; line-height: 1.55; }
.am-hero-badge { display: inline-flex; align-items: center; gap: 6px; padding: 4px 10px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); font-size: 12px; font-weight: 500; }
.am-hero-icon { display: grid; place-items: center; width: 60px; height: 60px; margin-top: 4px; border-radius: 50%; background: var(--muted); color: var(--accent); }
.am-hero-actions { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; margin-top: 6px; }
.am-hero-drop { font-size: 12px; color: var(--secondary); }
.am-templates-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; scroll-margin-top: 80px; }
.am-templates-head h3 { font-size: 15px; font-weight: 600; }
.am-tip { display: inline-flex; align-items: center; gap: 6px; padding: 5px 10px; border-radius: var(--r-sm); background: var(--warning-soft); color: var(--warning); font-size: 12px; }
.am-template-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 12px; }
.am-picker.compact .am-template-grid { grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); }
.am-template-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  background: var(--surface);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  transition: border-color var(--t), box-shadow var(--t), transform var(--t);
}
.am-template-card:hover { border-color: var(--line-strong); box-shadow: var(--shadow-md); transform: translateY(-1px); }
.am-template-card.active { border-color: var(--accent-solid); box-shadow: 0 0 0 1px var(--accent-solid); }
.am-template-thumb {
  position: relative;
  display: block;
  aspect-ratio: 1 / 1.414;
  overflow: hidden;
  border-radius: var(--r-sm);
  background: var(--muted);
}
.am-template-thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
.am-thumb-loading { position: absolute; inset: 0; background: linear-gradient(100deg, var(--muted) 30%, var(--hover) 50%, var(--muted) 70%); background-size: 200% 100%; animation: am-shimmer 1.4s ease-in-out infinite; }
.upload-thumb { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; color: var(--accent); font-size: 12px; font-weight: 500; border: 1.5px dashed var(--line-strong); }
.am-template-badge { position: absolute; left: 6px; top: 6px; padding: 2px 7px; border-radius: 999px; background: var(--accent-solid); color: #fff; font-size: 10.5px; font-weight: 600; }
.am-template-meta { display: flex; flex-direction: column; gap: 2px; padding: 0 2px 2px; }
.am-template-meta strong { font-size: 13px; font-weight: 600; }
.am-template-meta small { font-size: 11.5px; color: var(--secondary); line-height: 1.35; }

/* ---------- Sidebar sections & shared controls ---------- */
.am-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  background: var(--surface);
}
.am-section-warm { border-color: var(--am-warm-line); background: var(--am-warm-soft); }
.am-section-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.am-section-head h3 { font-size: 13.5px; font-weight: 600; letter-spacing: -0.01em; }
.am-badge { display: inline-flex; align-items: center; gap: 4px; padding: 2px 8px; border-radius: 999px; background: var(--muted); color: var(--secondary); font-size: 11px; font-weight: 500; text-transform: capitalize; }
.am-badge-busy { background: var(--accent-soft); color: var(--accent); text-transform: none; }
.am-help { font-size: 12.5px; line-height: 1.5; color: var(--secondary); }
.am-label { margin-bottom: -4px; font-size: 12px; font-weight: 500; color: var(--secondary); }
.am-full { width: 100%; justify-content: center; }

.am-toggle-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.am-toggle-row label { font-size: 13px; font-weight: 500; cursor: pointer; }
.am-toggle-row p { margin-top: 1px; font-size: 12px; line-height: 1.4; color: var(--secondary); }
.am-switch {
  position: relative;
  flex-shrink: 0;
  width: 36px;
  height: 20px;
  padding: 0;
  border: 0;
  border-radius: 999px;
  background: var(--line-strong);
  cursor: pointer;
  transition: background var(--t);
}
.am-switch span {
  position: absolute;
  left: 2px;
  top: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
  transition: transform var(--t);
}
.am-switch.on { background: var(--accent-solid); }
.am-switch.on span { transform: translateX(16px); }
.am-switch.warm.on { background: var(--am-warm); }
.am-switch:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }

.am-slider { display: flex; flex-direction: column; gap: 6px; }
.am-slider-head { display: flex; align-items: center; gap: 6px; }
.am-slider-head label { flex: 1; font-size: 12.5px; font-weight: 500; }
.am-slider-value { font-size: 12px; color: var(--secondary); font-variant-numeric: tabular-nums; }
.am-mini-btn, .am-step-btn {
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--secondary);
  cursor: pointer;
  transition: background var(--t), color var(--t);
}
.am-mini-btn { width: 20px; height: 20px; border-radius: 5px; }
.am-mini-btn:hover { background: var(--muted); color: var(--accent); }
.am-slider-row { display: flex; align-items: center; gap: 6px; }
.am-step-btn { width: 26px; height: 26px; flex-shrink: 0; border: 1px solid var(--line); border-radius: 7px; background: var(--surface); }
.am-step-btn:hover { background: var(--muted); color: var(--ink); }
.am-slider input[type="range"], .am-root input[type="range"] { accent-color: var(--accent-solid); }
.am-slider input[type="range"] {
  flex: 1;
  min-width: 0;
  height: 4px;
  margin: 8px 0;
  appearance: none;
  border-radius: 999px;
  background: linear-gradient(to right, var(--accent-solid) var(--fill, 0%), var(--line) var(--fill, 0%));
  cursor: pointer;
}
.am-slider input[type="range"]::-webkit-slider-thumb {
  appearance: none;
  width: 16px;
  height: 16px;
  border: 2px solid var(--accent-solid);
  border-radius: 50%;
  background: #fff;
  box-shadow: var(--shadow-sm);
}
.am-slider input[type="range"]::-moz-range-thumb {
  width: 12px;
  height: 12px;
  border: 2px solid var(--accent-solid);
  border-radius: 50%;
  background: #fff;
}
.am-slider input[type="range"]:focus-visible { outline: 2px solid var(--accent); outline-offset: 4px; }

.am-seg { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 2px; padding: 3px; border-radius: var(--r-md); background: var(--muted); }
.am-seg button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  min-height: 28px;
  padding: 0 6px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--secondary);
  font-size: 12px;
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--t), color var(--t);
}
.am-seg button:hover { color: var(--ink); }
.am-seg button.active { background: var(--surface); color: var(--ink); box-shadow: var(--shadow-xs); }

.am-chip-row { display: flex; flex-wrap: wrap; gap: 6px; }
.am-chip-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 28px;
  padding: 0 11px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: border-color var(--t), background var(--t), color var(--t);
}
.am-chip-btn:hover { border-color: var(--line-strong); background: var(--muted); }
.am-chip-btn.active { border-color: var(--accent-solid); background: var(--accent-soft); color: var(--accent); }

.am-text-field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; font-weight: 500; }
.am-text-field input, .am-search input {
  min-height: 34px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-weight: 400;
}
.am-text-field input:focus, .am-search:focus-within, .am-textarea:focus { outline: none; border-color: var(--accent-solid); box-shadow: 0 0 0 3px var(--accent-soft); }

/* ---------- Text panel ---------- */
.am-textarea {
  width: 100%;
  min-height: 190px;
  max-height: 46dvh;
  padding: 10px 12px;
  resize: vertical;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--canvas);
  color: var(--ink);
  font: inherit;
  font-size: 13.5px;
  line-height: 1.55;
  transition: border-color var(--t), box-shadow var(--t);
}
.am-text-stats { display: flex; gap: 12px; margin-top: -4px; font-size: 11.5px; color: var(--secondary); font-variant-numeric: tabular-nums; }

/* ---------- Mistake panel (warm card) ---------- */
.am-mistake { border-color: var(--am-warm-line); background: var(--am-warm-soft); }
.am-mistake-head { display: flex; align-items: center; gap: 10px; }
.am-mistake-head > div { flex: 1; min-width: 0; }
.am-mistake-head h3 { display: flex; align-items: center; gap: 6px; font-size: 13.5px; font-weight: 600; }
.am-mistake-head p { font-size: 12px; color: var(--secondary); }
.am-mistake-icon { display: grid; place-items: center; width: 32px; height: 32px; flex-shrink: 0; border-radius: var(--r-sm); background: var(--am-warm); color: #fff; }
:root[data-theme="dark"] .am-mistake-icon { color: #1a1208; }
.am-pill { padding: 1px 7px; border-radius: 999px; background: var(--surface); color: var(--am-warm); font-size: 11px; font-variant-numeric: tabular-nums; }
.am-mistake .am-slider input[type="range"] { background: linear-gradient(to right, var(--am-warm) var(--fill, 0%), var(--am-warm-line) var(--fill, 0%)); }
.am-mistake .am-slider input[type="range"]::-webkit-slider-thumb { border-color: var(--am-warm); }
.am-mistake .am-slider input[type="range"]::-moz-range-thumb { border-color: var(--am-warm); }
.am-mistake .am-step-btn { border-color: var(--am-warm-line); }
.am-off-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 30px;
  border: 1px solid var(--am-warm-line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--am-warm);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
}
.am-off-btn:hover { background: var(--am-warm-soft); }
.am-rate-grid, .am-cross-grid { display: grid; gap: 6px; }
.am-rate-grid { grid-template-columns: repeat(5, minmax(0, 1fr)); }
.am-cross-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); }
.am-mistake-actions { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
.am-kind-list { display: flex; flex-direction: column; gap: 6px; list-style: none; margin: 0; padding: 0; }
.am-kind {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 8px 10px;
  border: 1px solid var(--am-warm-line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  transition: border-color var(--t);
}
.am-kind:hover { border-color: var(--am-warm); }
.am-kind[aria-disabled="true"] { cursor: not-allowed; }
.am-kind-check { width: 16px; height: 16px; flex-shrink: 0; border: 1.5px solid var(--am-warm-line); border-radius: 4px; display: grid; place-items: center; }
.am-kind.on .am-kind-check { background: var(--am-warm); border-color: var(--am-warm); }
.am-kind.on .am-kind-check::after { content: ''; width: 4px; height: 8px; margin-top: -2px; border: solid #fff; border-width: 0 2px 2px 0; transform: rotate(45deg); }
.am-kind-text { display: flex; flex-direction: column; flex: 1; min-width: 0; }
.am-kind-text strong { font-size: 12.5px; font-weight: 600; }
.am-kind-text small { font-size: 11px; color: var(--secondary); line-height: 1.35; }
.am-kind-count { min-width: 22px; padding: 1px 6px; border-radius: 999px; background: var(--am-warm-soft); color: var(--am-warm); font-size: 11px; text-align: center; font-variant-numeric: tabular-nums; }
.am-rate-grid button, .am-cross-grid button {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 34px;
  padding: 4px;
  border: 1px solid var(--am-warm-line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font-size: 12px;
  cursor: pointer;
  transition: border-color var(--t), background var(--t);
}
.am-rate-grid button { flex-direction: column; gap: 0; }
.am-rate-grid small { font-size: 10px; color: var(--secondary); }
.am-cross-grid button span { font-size: 15px; color: var(--am-warm); }
.am-rate-grid button.active, .am-cross-grid button.active { border-color: var(--am-warm); background: var(--am-warm); color: #fff; }
.am-rate-grid button.active small, .am-cross-grid button.active span { color: inherit; }
:root[data-theme="dark"] .am-rate-grid button.active, :root[data-theme="dark"] .am-cross-grid button.active { color: #1a1208; }

/* ---------- Font panel ---------- */
.am-font-current { display: flex; flex-direction: column; gap: 8px; }
.am-font-slot { display: flex; flex-direction: column; gap: 8px; padding: 10px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--canvas); }
.am-font-sources { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }
.am-font-sources .btn { min-width: 0; padding-inline: 8px; white-space: nowrap; }
.am-font-slot-title { font-size: 11px; font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; color: var(--secondary); }
.am-font-trigger {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--canvas);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  transition: border-color var(--t);
}
.am-font-trigger:hover, .am-font-trigger[aria-expanded="true"] { border-color: var(--accent-solid); }
.am-font-trigger .am-font-sample { flex: 1; }
.am-font-trigger svg { color: var(--secondary); transition: transform var(--t); }
.am-font-trigger[aria-expanded="true"] svg { transform: rotate(180deg); }
.am-font-sample { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; line-height: 1.3; color: var(--ink); }
.am-font-name { display: flex; flex-direction: column; align-items: flex-end; flex-shrink: 0; font-size: 12px; font-weight: 500; }
.am-font-name small { font-size: 10.5px; font-weight: 400; color: var(--secondary); text-transform: capitalize; }
.am-font-browser { display: flex; flex-direction: column; gap: 8px; padding: 8px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); }
.am-search { display: flex; align-items: center; gap: 6px; padding-left: 10px; border: 1px solid var(--line); border-radius: var(--r-sm); color: var(--secondary); }
.am-search input { flex: 1; min-width: 0; border: 0; padding-left: 0; background: transparent; outline: none; }
.am-font-list { display: flex; flex-direction: column; gap: 2px; max-height: 300px; overflow-y: auto; list-style: none; margin: 0; padding: 0; }
.am-font-list button {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 8px 10px;
  border: 1px solid transparent;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--ink);
  text-align: left;
  cursor: pointer;
}
.am-font-list button:hover { background: var(--muted); }
.am-font-list button.active { border-color: var(--accent-solid); background: var(--accent-soft); }
.am-font-list .am-font-sample { flex: 1; }
.am-empty { padding: 16px; text-align: center; font-size: 12.5px; color: var(--secondary); }

/* ---------- Pen panel ---------- */
.am-pen-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }
.am-pen-grid button {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 38px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
  transition: border-color var(--t), background var(--t);
}
.am-pen-grid button:hover { background: var(--muted); }
.am-pen-grid button.active { border-color: var(--accent-solid); background: var(--accent-soft); color: var(--accent); }
.am-pen-card { padding: 10px 12px; border-radius: var(--r-md); background: var(--muted); }
.am-pen-card > div { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.am-pen-card strong { font-size: 13px; }
.am-pen-card p { margin-top: 4px; font-size: 12px; line-height: 1.45; color: var(--secondary); }
.am-pen-card .am-badge { background: var(--surface); }
.am-ink-list { display: flex; flex-direction: column; gap: 4px; list-style: none; margin: 0; padding: 0; }
.am-ink-list button {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 7px 8px;
  border: 1px solid transparent;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--ink);
  text-align: left;
  cursor: pointer;
}
.am-ink-list button:hover { background: var(--muted); }
.am-ink-list button.active { border-color: var(--line-strong); background: var(--muted); }
.am-swatch { display: grid; place-items: center; width: 24px; height: 24px; flex-shrink: 0; border-radius: 50%; color: #fff; box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.12); }
.am-ink-text { display: flex; flex-direction: column; min-width: 0; }
.am-ink-text strong { font-size: 12.5px; font-weight: 500; }
.am-ink-text small { font-size: 11px; color: var(--secondary); }
.am-color-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; font-size: 12.5px; font-weight: 500; cursor: pointer; }
.am-color-row input[type="color"] { width: 40px; height: 28px; padding: 2px; border: 1px solid var(--line); border-radius: var(--r-sm); background: var(--surface); cursor: pointer; }

/* ---------- Export panel & menu ---------- */
.am-export-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }
.am-export-grid button {
  display: grid;
  grid-template-columns: auto 1fr;
  grid-template-rows: auto auto;
  column-gap: 8px;
  align-items: center;
  padding: 9px 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--surface);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  transition: border-color var(--t), background var(--t), box-shadow var(--t);
}
.am-export-grid button svg { grid-row: span 2; color: var(--accent); }
.am-export-grid strong { font-size: 13px; }
.am-export-grid small { font-size: 11px; color: var(--secondary); }
.am-export-grid button:hover:not(:disabled) { border-color: var(--accent-solid); box-shadow: var(--shadow-sm); }
.am-export-grid button:disabled { opacity: 0.45; cursor: not-allowed; }

.am-export { position: relative; }
.am-menu {
  position: absolute;
  right: 0;
  top: calc(100% + 6px);
  z-index: 30;
  display: flex;
  flex-direction: column;
  width: 248px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  background: var(--surface);
  box-shadow: var(--shadow-pop);
}
.am-menu button {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 9px 10px;
  border: 0;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--ink);
  text-align: left;
  cursor: pointer;
}
.am-menu button svg { margin-top: 2px; color: var(--accent); flex-shrink: 0; }
.am-menu button:hover:not(:disabled), .am-menu button:focus-visible { background: var(--muted); outline: none; }
.am-menu button:disabled { opacity: 0.45; cursor: not-allowed; }
.am-menu span { display: flex; flex-direction: column; }
.am-menu strong { font-size: 13px; font-weight: 500; }
.am-menu small { font-size: 11.5px; color: var(--secondary); }

/* ---------- Dialogs ---------- */
.am-dialog { display: flex; flex-direction: column; max-height: calc(100dvh - 48px); }
.am-dialog-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 14px 18px; border-bottom: 1px solid var(--line); }
.am-dialog-head h2 { font-size: 15.5px; font-weight: 600; letter-spacing: -0.01em; }
.am-dialog-body { display: flex; flex: 1 1 auto; min-height: 0; flex-direction: column; gap: 14px; padding: 18px; overflow-y: auto; }
.am-dialog-body > * { flex-shrink: 0; }
.am-dialog-foot { display: flex; justify-content: flex-end; gap: 8px; padding-top: 4px; }
.am-page-paper-bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--muted); }
.am-page-paper-bar p { margin: 0; font-size: 12.5px; line-height: 1.45; color: var(--secondary); }
.am-page-paper-bar strong { color: var(--ink); font-weight: 600; }
.am-page-paper-actions { display: flex; flex-wrap: wrap; gap: 6px; }
.am-page-paper-actions .btn { display: inline-flex; align-items: center; gap: 6px; min-height: 32px; padding: 0 10px; font-size: 12.5px; }
.am-help-list { display: flex; flex-direction: column; gap: 12px; margin: 0; }
.am-help-list dt { font-size: 13px; font-weight: 600; }
.am-help-list dd { margin: 2px 0 0; font-size: 12.5px; line-height: 1.5; color: var(--secondary); }

/* ---------- Responsive ---------- */
.am-mobile-tabs { display: none; }

@media (max-width: 960px) {
  /* Each tab is its own scroll container so the toolbar and tab bar stay put. */
  .am-body { flex-direction: column; }
  .am-stage { flex: 1; padding: 16px 14px 32px; }
  .am-sidebar {
    flex: 1;
    width: 100%;
    border-left: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    align-content: start;
    align-items: start;
  }
  .am-body[data-mobile-view="preview"] .am-sidebar,
  .am-body[data-mobile-view="edit"] .am-stage { display: none; }

  .am-mobile-tabs {
    display: block;
    flex-shrink: 0;
    padding: 6px 10px calc(6px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--line);
    background: var(--surface);
  }
  .am-mobile-tabs-track {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px;
    padding: 3px;
    border-radius: 10px;
    background: var(--muted);
  }
  .am-mobile-tabs button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 34px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--secondary);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: background var(--t), color var(--t), box-shadow var(--t);
  }
  .am-mobile-tabs button.active { background: var(--surface); color: var(--ink); box-shadow: 0 1px 2px rgba(15, 23, 42, .12); }
  .am-mobile-tabs-count {
    min-width: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 10.5px;
    line-height: 16px;
    font-variant-numeric: tabular-nums;
  }

  /* Toolbar: one compact action row + one swipeable style strip. */
  .am-root .qb-wrap { flex-direction: column; align-items: stretch; }
  .am-root .am-actionbar {
    order: -1;
    width: 100%;
    gap: 6px;
    margin-left: 0;
    padding: 5px 10px;
    border-left: 0;
    border-bottom: 1px solid var(--line);
  }
  .am-root .am-actionbar-icons { gap: 0; margin-left: auto; }
  .am-root .am-btn-group { padding: 1px; border-radius: 9px; }
  .am-root .am-actionbar-icons .icon-button { min-height: 0; min-width: 0; width: 32px; height: 32px; }
  .am-root .am-actionbar .am-btn-group .icon-button { min-height: 0; min-width: 0; width: 30px; height: 28px; }
  .am-root .am-actionbar .btn.secondary.btn-sm,
  .am-root .am-actionbar .btn.primary.btn-sm { min-height: 0; height: 32px; padding: 0 10px; font-size: 13px; border-radius: 8px; }
  .am-root .am-actionbar .btn.secondary.btn-sm span { display: none; }

  .am-root .qb { flex: none; flex-wrap: nowrap; overflow-x: auto; width: 100%; gap: 6px; padding: 5px 10px; scrollbar-width: none; -webkit-overflow-scrolling: touch; }
  .am-root .qb .qb-menu { position: fixed; top: 96px !important; left: 12px !important; right: auto !important; max-width: calc(100vw - 24px); }
  .am-root .qb::-webkit-scrollbar { display: none; }
  .am-root .qb .am-brand, .am-root .qb .am-brand + .qb-divider { display: none; }
  .am-root .qb-group { border-radius: 8px; }
  .am-root .qb > .qb-pill { border-radius: 8px; }
  .am-root .qb-btn { min-height: 30px; padding: 0 8px; gap: 5px; font-size: 12.5px; border-radius: 7px; }
  .am-root .qb-arrow { padding: 0 6px; border-radius: 0 7px 7px 0; }
  .am-root .qb-font span { font-size: 15px; max-width: 96px; }
  .am-root .qb-value { min-width: 28px; font-size: 13px; }
  .am-root .qb-seg { padding: 2px; }
  .am-root .qb-seg .qb-btn { min-height: 24px; padding: 0 6px; }
  .am-root .qb-dot { width: 14px; height: 14px; }
  .am-root .qb-two small { font-size: 10px; }
  .am-root .qb-warm > .qb-btn:last-child { border-radius: 0 7px 7px 0; }

  /* Touch devices otherwise inflate every icon button to 40px. */
  .am-root .icon-button, .am-root .icon-btn-sm { min-width: 0; min-height: 0; }
  .am-root .am-sidebar .btn-sm { min-height: 0; }

  .am-floating-backdrop { justify-content: center; align-items: flex-end; padding: 12px; }
  .am-floating-dialog { width: 100%; max-width: 480px; max-height: 70dvh; overflow-y: auto; }
}
@media (max-width: 640px) {
  .am-toolbar { flex-wrap: wrap; padding: 8px 10px; gap: 6px; }
  .am-actionbar { flex-wrap: wrap; gap: 6px; padding: 6px 8px; }
  .am-root .am-sidebar { grid-template-columns: 1fr; gap: 8px; padding: 10px; }
  .am-root .am-stage { padding: 10px 10px 24px; }
  .am-root .am-section { gap: 10px; padding: 12px; border-radius: 12px; }
  .am-root .am-section-head h3 { font-size: 13px; }
  .am-root .am-section-toggle { width: 28px; height: 28px; }
  .am-root .am-sidebar .btn-sm { min-height: 32px; }
  .am-upload-hero { padding: 24px 14px; }
  .am-template-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .am-diagram-tools { top: auto; bottom: -44px; }
  .am-page-actions { opacity: 1; }
  .am-stage-bar { gap: 8px; }
  .am-root .am-paper-chip { min-height: 38px; }
  .am-root .am-stage, .am-root .am-sidebar { min-width: 0; overscroll-behavior-y: contain; }
  .am-root .am-stage-bar { flex-wrap: wrap; }
  .am-root .am-mobile-tabs button { min-height: 42px; }
  .am-root .am-actionbar { min-width: 0; }
  .am-root .am-actionbar-icons .icon-button { width: 36px; height: 40px; }
  .am-root .am-actionbar .btn.btn-sm { min-height: 40px; }
  .am-root .qb .qb-btn { min-height: 38px; }
  .am-textarea { min-height: 200px; max-height: 46dvh; font-size: 16px; }
}

/* Quick toolbar: unified 1-line tool strip */
.qb-wrap {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  position: sticky;
  top: 0;
  z-index: 20;
  background: var(--surface);
  border-bottom: 1px solid var(--line);
}
.qb {
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  flex-shrink: 0;
  padding: 8px 16px;
  overflow: visible;
  background: var(--surface);
}
.qb-divider {
  width: 1px;
  height: 24px;
  background: var(--line);
  margin: 0 2px;
  flex-shrink: 0;
}
.qb .icon-button {
  width: 34px;
  height: 34px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  color: var(--ink);
  flex-shrink: 0;
  cursor: pointer;
  transition: background var(--t), border-color var(--t), color var(--t);
}
.qb .icon-button:hover:not(:disabled) {
  background: var(--canvas);
  border-color: var(--line-strong);
}
.qb .icon-button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.qb .am-btn-group .icon-button {
  border: 0;
  border-radius: 7px;
  background: transparent;
  width: 30px;
  height: 30px;
}
.qb .am-btn-group .icon-button:hover:not(:disabled) {
  background: var(--canvas);
}
.qb .btn.secondary.btn-sm {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  padding: 0 10px;
  border-radius: 9px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  flex-shrink: 0;
  cursor: pointer;
  transition: background var(--t), border-color var(--t);
}
.qb .btn.secondary.btn-sm:hover:not(:disabled) {
  background: var(--canvas);
  border-color: var(--line-strong);
}
.qb .btn.secondary.btn-sm:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.qb .am-export {
  flex-shrink: 0;
}
.qb .btn.primary.btn-sm {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  padding: 0 12px;
  border-radius: 9px;
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  flex-shrink: 0;
}
.qb-group { position: relative; display: flex; align-items: stretch; flex-shrink: 0; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.qb-group .qb-group { border: 0; border-radius: 0; background: transparent; }
.qb-btn { display: inline-flex; align-items: center; justify-content: center; gap: 6px; min-height: 36px; padding: 0 10px; border: 0; background: transparent; color: var(--ink); font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; border-radius: 9px; white-space: nowrap; }
.qb-btn:hover:not(:disabled) { background: var(--canvas); }
.qb-btn:disabled { opacity: .4; cursor: not-allowed; }
.qb-btn:focus-visible { outline: 2px solid var(--am-warm); outline-offset: 1px; }
.qb > .qb-pill { border: 1px solid var(--line); border-radius: 10px; }
.qb-pill.on { color: var(--am-warm); background: var(--am-warm-soft); }
.qb-arrow { padding: 0 8px; border-left: 1px solid var(--line); border-radius: 0 9px 9px 0; color: var(--secondary); }
.qb-arrow svg { transition: transform .15s; }
.qb-rot { transform: rotate(180deg); }
.qb-font span { padding: 0 4px; font-size: 16px; font-weight: 400; max-width: 130px; overflow: hidden; text-overflow: ellipsis; }
.qb-value { min-width: 38px; display: grid; place-items: center; font-weight: 700; font-size: 14px; font-variant-numeric: tabular-nums; }
.qb-seg { padding: 3px; gap: 2px; }
.qb-seg .qb-btn { min-height: 30px; padding: 0 8px; }
.qb-seg .qb-btn.on { background: var(--am-warm-soft); color: var(--am-warm); }
.qb-dot { width: 18px; height: 18px; border-radius: 50%; box-shadow: inset 0 0 0 2px rgba(255,255,255,.4); }
.qb-two { display: flex; flex-direction: column; line-height: 1.1; text-align: left; }
.qb-two small { font-size: 10.5px; font-weight: 500; color: var(--am-warm); }
.qb-warm { background: var(--am-warm-soft); border-color: var(--am-warm-line); }
.qb-warm > .qb-btn { border-left: 1px solid var(--am-warm-line); border-radius: 0; }
.qb-warm > .qb-btn:last-child { border-radius: 0 9px 9px 0; }
.qb-badge { padding: 1px 7px; border-radius: 6px; background: var(--am-warm); color: #fff; font-size: 11px; }
.qb-menu {
  position: absolute; z-index: 60; min-width: 220px; max-width: 260px;
  padding: 8px; display: flex; flex-direction: column; gap: 4px;
  background: var(--surface); border: 1px solid var(--line); border-radius: 12px;
  box-shadow: 0 12px 32px rgba(0,0,0,.18);
}
.qb-menu-scroll { max-height: 300px; overflow-y: auto; display: flex; flex-direction: column; gap: 2px; }
.qb-menu-label { margin: 4px 4px 2px; font-size: 10.5px; font-weight: 700; letter-spacing: .06em; text-transform: uppercase; color: var(--secondary); }
.qb-item { padding: 7px 10px; border: 0; border-radius: 8px; background: transparent; color: var(--ink); font: inherit; font-size: 13px; text-align: left; cursor: pointer; }
.qb-item:hover { background: var(--canvas); }
.qb-item.on { background: var(--am-warm-soft); color: var(--am-warm); font-weight: 600; }
.qb-chips { display: flex; flex-wrap: wrap; gap: 6px; padding: 0 2px 4px; }
.qb-chip { padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
.qb-chip.on { background: var(--am-warm); border-color: var(--am-warm); color: #fff; }
.qb-swatches { display: flex; flex-wrap: wrap; gap: 8px; padding: 2px 4px 4px; }
.qb-swatch { width: 28px; height: 28px; border-radius: 50%; border: 2px solid var(--surface); box-shadow: 0 0 0 1px var(--line); cursor: pointer; }
.qb-swatch.on { box-shadow: 0 0 0 2px var(--am-warm); }
.qb-slider { display: flex; flex-direction: column; gap: 2px; min-width: 110px; flex-shrink: 0; font-size: 10.5px; font-weight: 700; letter-spacing: .05em; text-transform: uppercase; color: var(--secondary); }
.qb-slider span { display: flex; justify-content: space-between; }
.qb-slider b { color: var(--ink); font-variant-numeric: tabular-nums; }
.qb-slider input { accent-color: var(--am-warm); }

/* Compact toolbar: 30px controls, tighter rhythm, same readable 12.5-13px type */
.qb { gap: 6px; padding: 6px 12px; }
.qb-group { border-radius: 8px; }
.qb-btn { min-height: 30px; padding: 0 8px; gap: 5px; font-size: 12.5px; border-radius: 7px; }
.qb-btn svg { width: 15px; height: 15px; }
.qb > .qb-pill { border-radius: 8px; }
.qb-arrow { padding: 0 5px; border-radius: 0 7px 7px 0; }
.qb-font span { font-size: 15px; max-width: 150px; }
.qb-value { min-width: 30px; font-size: 13px; }
.qb-seg { padding: 2px; }
.qb-seg .qb-btn { min-height: 26px; padding: 0 6px; }
.qb-dot { width: 15px; height: 15px; }
.qb-two small { font-size: 10px; }
.qb-badge { padding: 0 6px; font-size: 10.5px; line-height: 18px; }
.qb-divider { height: 20px; }
.am-actionbar { gap: 4px; padding: 6px 12px 6px 10px; }
.am-actionbar .btn.secondary.btn-sm,
.am-actionbar .btn.primary.btn-sm { min-height: 30px; padding: 0 9px; gap: 5px; font-size: 12.5px; border-radius: 8px; }
.am-actionbar .btn svg { width: 15px; height: 15px; }
.am-actionbar .am-btn-group { padding: 1px; border-radius: 8px; }
.am-actionbar .am-btn-group .icon-button { width: 26px; height: 26px; border-radius: 6px; }
.am-actionbar .am-btn-group .icon-button svg,
.am-actionbar-icons .icon-button svg { width: 15px; height: 15px; }
.am-actionbar-icons { gap: 0; margin-left: 2px; }
.am-actionbar-icons .icon-button { width: 28px; height: 28px; border: 0; background: transparent; border-radius: 7px; color: var(--secondary); cursor: pointer; }
.am-actionbar-icons .icon-button:hover { background: var(--canvas); color: var(--ink); }
@media (max-width: 1500px) { .am-actionbar .btn.secondary.btn-sm span { display: none; } .am-actionbar .btn.secondary.btn-sm { padding: 0 8px; } }
.am-section-tools { display: flex; align-items: center; gap: 6px; margin-left: auto; }
.am-section-toggle {
  display: grid; place-items: center; width: 28px; height: 28px; flex-shrink: 0;
  border: 1px solid var(--line); border-radius: 8px; background: var(--surface);
  color: var(--secondary); cursor: pointer; transition: background var(--t), color var(--t);
}
.am-menu.am-menu-fixed { position: fixed; right: auto; z-index: 60; }
.am-mistake .am-section-toggle { border-color: var(--am-warm-line); }
.am-section-toggle:hover { background: var(--canvas); color: var(--ink); }
.am-section-toggle:focus-visible { outline: 2px solid var(--am-warm); outline-offset: 1px; }
.am-section-toggle svg { transition: transform .18s ease; }
.am-section.collapsed .am-section-toggle svg { transform: rotate(-90deg); }
.am-section-body { display: flex; flex-direction: column; gap: inherit; animation: qb-drop .16s ease-out; }
.am-section.collapsed { gap: 0; }
@media (prefers-reduced-motion: reduce) { .am-section-body { animation: none; } }

/* ---------- Page number controls (Realism panel) & on-page hotspot ---------- */
.am-pnum-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--canvas);
}
.am-pnum-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.am-pnum-head .am-label { margin-bottom: 0; }
.am-pnum-reset {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--secondary);
  font-size: 11px;
  font-weight: 500;
  cursor: pointer;
  transition: border-color var(--t), color var(--t);
}
.am-pnum-reset:hover { border-color: var(--accent-solid); color: var(--accent); }
.am-pnum-pos-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 6px;
}
.am-pnum-pos-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 32px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: border-color var(--t), background var(--t), color var(--t);
}
.am-pnum-pos-btn:hover { border-color: var(--line-strong); background: var(--muted); }
.am-pnum-pos-btn.active {
  border-color: var(--accent-solid);
  background: var(--accent-soft);
  color: var(--accent);
}
.am-pnum-dot {
  position: relative;
  width: 14px;
  height: 18px;
  border: 1.5px solid currentColor;
  border-radius: 2px;
  opacity: 0.75;
  flex-shrink: 0;
}
.am-pnum-dot::after {
  content: '';
  position: absolute;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: currentColor;
}
.am-pnum-dot-top-left::after { left: 1.5px; top: 1.5px; }
.am-pnum-dot-top-center::after { left: 3.5px; top: 1.5px; }
.am-pnum-dot-top-right::after { right: 1.5px; top: 1.5px; }
.am-pnum-dot-bottom-left::after { left: 1.5px; bottom: 1.5px; }
.am-pnum-dot-bottom-center::after { left: 3.5px; bottom: 1.5px; }
.am-pnum-dot-bottom-right::after { right: 1.5px; bottom: 1.5px; }

.am-pnum-fmt-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 6px;
}
.am-pnum-fmt-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
  min-height: 42px;
  padding: 4px 6px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
  transition: border-color var(--t), background var(--t), color var(--t);
}
.am-pnum-fmt-btn strong { font-size: 12.5px; font-weight: 600; }
.am-pnum-fmt-btn small { font-size: 10px; color: var(--secondary); }
.am-pnum-fmt-btn:hover { border-color: var(--line-strong); background: var(--muted); }
.am-pnum-fmt-btn.active {
  border-color: var(--accent-solid);
  background: var(--accent-soft);
  color: var(--accent);
}
.am-pnum-fmt-btn.active small { color: var(--accent); }
.am-pnum-hint {
  font-size: 11.5px;
  line-height: 1.4;
  color: var(--secondary);
}

.am-pnum-hotspot {
  position: absolute;
  z-index: 3;
  border: 1.5px dashed transparent;
  border-radius: 6px;
  cursor: grab;
  touch-action: none;
  user-select: none;
  transition: border-color 0.15s ease, background 0.15s ease;
}
.am-pnum-hotspot:hover {
  border-color: rgba(185, 84, 26, 0.7);
  background: rgba(185, 84, 26, 0.08);
}
.am-pnum-hotspot:active {
  cursor: grabbing;
  border-color: #b9541a;
  background: rgba(185, 84, 26, 0.12);
}

/* Non-blurring floating inspector for per-page layout customization */
.modal-card {
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: var(--r-xl);
  box-shadow: var(--shadow-pop);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.am-floating-backdrop {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: flex;
  justify-content: flex-end;
  align-items: flex-start;
  padding: 72px 20px 20px;
  background: rgba(0, 0, 0, 0.08);
}
.am-floating-dialog {
  max-height: calc(100dvh - 92px);
  width: 348px;
  max-width: calc(100vw - 32px);
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: var(--r-xl);
  box-shadow: 0 18px 42px rgba(0, 0, 0, 0.22);
}
.am-slider input[type="range"] {
  touch-action: none;
}


/* Move text by line / words / page */
.qb-arrange .qb-btn { min-width: 52px; font-size: 11.5px; letter-spacing: .06em; text-transform: uppercase; }
.am-arrange-bar { display: flex; align-items: center; gap: 12px; min-width: 0; }
.am-arrange-hint { display: inline-flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--secondary); white-space: nowrap; }
.am-arrange-hint kbd { padding: 0 5px; border: 1px solid var(--line); border-radius: 4px; background: var(--surface); font: inherit; font-size: 11px; }
.am-arrange-reset {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 28px;
  padding: 0 10px;
  border: 1px solid var(--am-warm-line);
  border-radius: 999px;
  background: var(--am-warm-soft);
  color: var(--am-warm);
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}
.am-arrange-reset:hover { border-color: var(--am-warm); }
.am-arrange-reset:focus-visible { outline: 2px solid var(--am-warm); outline-offset: 1px; }
.am-arrange { position: absolute; inset: 0; z-index: 1; pointer-events: none; }
.am-arrange-block {
  position: absolute;
  pointer-events: auto;
  border: 1.5px dashed transparent;
  border-radius: 4px;
  cursor: grab;
  touch-action: pan-x pan-y pinch-zoom;
  user-select: none;
  transition: border-color .12s, background-color .12s;
}
.am-arrange-block:hover { border-color: rgba(46, 99, 214, 0.55); background: rgba(46, 99, 214, 0.05); }
.am-arrange-block.selected {
  border-style: solid;
  border-color: var(--accent-solid);
  background: rgba(46, 99, 214, 0.09);
  touch-action: none;
}
body.am-arranging, body.am-arranging * { cursor: grabbing !important; user-select: none; }
@media (max-width: 760px) {
  .am-arrange-bar { gap: 8px; }
  .qb-arrange .qb-btn { min-width: 0; font-size: 11px; }
}

/* ---------- Tool panel layout: boxed, compact, responsive ---------- */
.am-root { --am-sidebar-w: clamp(304px, 27vw, 360px); }
.am-section, .am-dialog { container-type: inline-size; }
.am-section { gap: 12px; padding: 12px; }
.am-section-head { min-height: 28px; }
.am-section-head h3 { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

.am-section-body, .am-dialog-body, .am-pnum-card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  align-items: start;
  gap: 12px;
}
.am-section-body > *, .am-dialog-body > *, .am-pnum-card > * { min-width: 0; }

/* Two-up sliders whenever the box is wide enough (tablet grid, dialogs). */
@container (min-width: 380px) {
  .am-section-body, .am-dialog-body, .am-pnum-card { grid-template-columns: repeat(2, minmax(0, 1fr)); column-gap: 14px; }
  .am-section-body > *, .am-dialog-body > *, .am-pnum-card > * { grid-column: 1 / -1; }
  .am-section-body > .am-slider, .am-dialog-body > .am-slider, .am-pnum-card > .am-slider { grid-column: auto; }
}

/* Button rows: equal boxed cells instead of ragged wrapping pills. */
.am-chip-row { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }
.am-chip-row > :last-child:nth-child(odd) { grid-column: 1 / -1; }
@container (min-width: 560px) {
  .am-chip-row { grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); }
  .am-chip-row > :last-child:nth-child(odd) { grid-column: auto; }
}
.am-chip-row > .am-chip-btn,
.am-chip-row > .btn,
.am-chip-row > button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  width: 100%;
  min-width: 0;
  min-height: 32px;
  height: auto;
  margin: 0;
  padding: 0 6px;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font-size: 11.5px;
  font-weight: 500;
  line-height: 1.2;
  text-align: center;
  white-space: nowrap;
}
.am-chip-row > button:hover:not(:disabled) { border-color: var(--line-strong); background: var(--muted); }
.am-chip-row > button.active { border-color: var(--accent-solid); background: var(--accent-soft); color: var(--accent); }
.am-chip-row > button svg { flex-shrink: 0; }

/* Segmented controls never overflow their box. */
.am-seg button { min-width: 0; padding: 4px; white-space: normal; line-height: 1.15; text-align: center; }

.am-toggle-row > div { min-width: 0; }
.am-color-row { min-height: 32px; }

/* Tablet: two-up box grid; phone: single column. */
@media (max-width: 960px) {
  .am-root .am-sidebar { grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr)); gap: 12px; padding: 12px; }
  .am-root .am-sidebar .btn-sm { min-height: 32px; }
}
@media (max-width: 640px) {
  .am-root .am-sidebar { grid-template-columns: minmax(0, 1fr); gap: 10px; padding: 10px; }
  .am-root .am-section { padding: 12px; }
}

/* ---------- Per-page tool bar ---------- */
.am-page-bar { flex-wrap: wrap; row-gap: 6px; min-height: 36px; }
.am-page-num { flex-wrap: wrap; row-gap: 4px; min-width: 0; }
.am-page-num small { margin-left: -2px; }
.am-page-actions {
  align-items: center;
  gap: 0;
  margin-left: auto;
  padding: 2px;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--surface);
  box-shadow: var(--shadow-xs);
  opacity: 1;
}
.am-page-actions .icon-button {
  display: grid;
  place-items: center;
  width: 32px;
  height: 30px;
  min-width: 0;
  min-height: 0;
  padding: 0;
  border-radius: 7px;
  color: var(--secondary);
}
.am-page-actions .icon-button + .icon-button { position: relative; }
.am-page-actions .icon-button + .icon-button::before {
  content: '';
  position: absolute;
  left: 0;
  top: 7px;
  bottom: 7px;
  width: 1px;
  background: var(--line);
}
.am-page-actions .icon-button:hover { background: var(--muted); color: var(--ink); }
.am-page-actions .icon-button.active { background: var(--accent-soft); color: var(--accent); }
.am-page:not(.active):not(:hover) .am-page-actions { box-shadow: none; }

.am-stage-bar { flex-wrap: wrap; row-gap: 8px; }
.am-page-paper-bar { width: 100%; }
@media (max-width: 640px) {
  .am-page-actions .icon-button { width: 36px; height: 32px; }
  .am-page-paper-actions { width: 100%; }
  .am-page-paper-actions .btn { flex: 1 1 0; justify-content: center; }
  .am-floating-dialog { width: 100%; }
}

/* ---------- Font from handwriting sample ---------- */
.am-sf { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; align-items: start; }
@container (min-width: 760px) {
  .am-sf { grid-template-columns: minmax(280px, 340px) minmax(0, 1fr); gap: 20px; }
}
.am-sf-side, .am-sf-main { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
.am-sf-intro, .am-sf-empty p, .am-sf-coverage { margin: 0; font-size: 13px; line-height: 1.5; color: var(--secondary); }
.am-sf-empty { padding: 14px; border: 1px dashed var(--line-strong); border-radius: var(--r-md); background: var(--canvas); }
.am-sf-tabs { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
.am-sf-tab { display: inline-flex; align-items: center; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); font-size: 12.5px; }
.am-sf-tab button { display: inline-flex; align-items: center; padding: 5px 4px 5px 12px; background: none; border: 0; color: inherit; cursor: pointer; font: inherit; }
.am-sf-tab .am-sf-tab-x { padding: 5px 9px 5px 4px; color: var(--secondary); }
.am-sf-tab.active { border-color: var(--accent-solid); background: var(--accent-soft); color: var(--accent); }
.am-sf-field { display: flex; flex-direction: column; gap: 6px; }
.am-sf-field-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.am-sf-field-head label { font-size: 12.5px; font-weight: 500; color: var(--secondary); }
.am-sf-text.am-textarea { min-height: 112px; max-height: 220px; resize: vertical; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 13px; line-height: 1.6; }
.am-sf-note { margin: 0; font-size: 12px; line-height: 1.45; color: var(--secondary); }
.am-sf-summary { display: flex; flex-direction: column; gap: 6px; }
.am-sf-status { display: flex; align-items: flex-start; gap: 6px; margin: 0; padding: 7px 10px; border-radius: var(--r-sm); font-size: 12.5px; line-height: 1.45; }
.am-sf-status svg { flex-shrink: 0; margin-top: 2px; }
.am-sf-status.ok { background: var(--positive-soft); color: var(--positive); }
.am-sf-status.off { background: var(--warning-soft); color: var(--warning); }
.am-sf-rows { display: flex; flex-direction: column; max-height: 168px; overflow-y: auto; margin: 0; padding: 0; list-style: none; border: 1px solid var(--line); border-radius: var(--r-sm); }
.am-sf-rows li { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 6px 10px; font-size: 12.5px; border-top: 1px solid var(--line); }
.am-sf-rows li:first-child { border-top: 0; }
.am-sf-row-text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.am-sf-row-count { flex-shrink: 0; font-variant-numeric: tabular-nums; font-weight: 600; }
.am-sf-rows li.ok .am-sf-row-count { color: var(--positive); }
.am-sf-rows li.off .am-sf-row-count { color: var(--warning); }
.am-sf-stage { max-height: min(56vh, 540px); overflow: auto; border: 1px solid var(--line); border-radius: var(--r-md); background: #fff; }
.am-sf-canvas { position: relative; }
.am-sf-canvas img { display: block; width: 100%; height: auto; user-select: none; }
.am-sf-canvas svg { position: absolute; inset: 0; width: 100%; height: 100%; }
.am-sf-piece { cursor: pointer; }
.am-sf-piece rect { fill: transparent; stroke-width: 1.5; vector-effect: non-scaling-stroke; }
.am-sf-piece text { font-family: ui-sans-serif, system-ui, sans-serif; font-weight: 600; paint-order: stroke; stroke: #fff; stroke-width: 4px; pointer-events: none; }
.am-sf-piece.ok rect { stroke: #2563eb; }
.am-sf-piece.ok text { fill: #2563eb; }
.am-sf-piece.off rect { stroke: #d97706; }
.am-sf-piece.off text { fill: #b45309; }
.am-sf-piece:hover rect { fill: rgba(37, 99, 235, 0.08); }
.am-sf-piece.active rect { fill: rgba(37, 99, 235, 0.16); stroke: #1d4ed8; stroke-width: 2.5; }
.am-sf-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; min-height: 32px; font-size: 13px; }
.am-sf-actions > span { margin-right: auto; }
.am-sf-hint { font-size: 12.5px; color: var(--secondary); }
.am-sf-drop { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; min-height: 260px; padding: 24px; border: 1.5px dashed var(--line-strong); border-radius: var(--r-md); background: var(--canvas); color: var(--secondary); font: inherit; font-size: 13px; text-align: center; cursor: pointer; transition: border-color .15s, background .15s; }
.am-sf-drop strong { font-size: 14px; color: var(--primary, inherit); }
.am-sf-drop:hover, .am-sf-drop.dragging { border-color: var(--accent-solid); background: var(--accent-soft); }
.am-sf-foot { position: sticky; bottom: -18px; z-index: 1; display: flex; flex-wrap: wrap; align-items: flex-end; gap: 12px; margin: 0 -18px -18px; padding: 12px 18px 16px; border-top: 1px solid var(--line); background: var(--surface); }
.am-sf-name { flex: 0 1 220px; }
.am-sf-coverage { flex: 1 1 200px; align-self: center; }
.am-sf-buttons { display: flex; gap: 8px; margin-left: auto; }
"##;
