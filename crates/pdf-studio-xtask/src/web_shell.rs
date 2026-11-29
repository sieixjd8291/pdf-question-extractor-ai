pub(crate) const INDEX: &str = r##"<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width,initial-scale=1.0,viewport-fit=cover,interactive-widget=resizes-content" />
    <meta name="theme-color" content="#f6f7f9" />
    <meta name="description" content="Extract examination, assignment, worksheet, and question-paper questions automatically with AI boundary detection, tight cropping, and export to PNG, JPG, SVG, and ZIP." />
    <link rel="preconnect" href="https://fonts.googleapis.com" />
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
    <link rel="dns-prefetch" href="https://cdn.jsdelivr.net" />
    <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;600&display=swap" rel="stylesheet" media="print" onload="this.media='all'" />
    <noscript><link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;600&display=swap" rel="stylesheet" /></noscript>
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <title>PDF Studio</title>
    <style>
      #boot-shell{position:fixed;inset:0;z-index:9999;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px;background:#f6f7f9;color:#111827;font-family:Inter,system-ui,-apple-system,sans-serif}
      @media(prefers-color-scheme:dark){#boot-shell{background:#0b0f17;color:#f3f4f6}}
      #boot-shell .boot-spinner{width:28px;height:28px;border:3px solid rgba(127,127,127,.25);border-top-color:#2563eb;border-radius:50%;animation:boot-spin .75s linear infinite}
      #boot-shell .boot-title{font-size:15px;font-weight:600;letter-spacing:-.01em}
      #boot-shell .boot-sub{font-size:12px;opacity:.65}
      @keyframes boot-spin{to{transform:rotate(360deg)}}
    </style>
    <link data-trunk rel="copy-file" href="../../public/favicon.svg" />
    <link data-trunk rel="copy-dir" href="../../public/fonts" />
    <link data-trunk rel="copy-dir" href="../../public/papers" />
    <link data-trunk rel="copy-dir" href="../../public/models" />
    <link data-trunk rel="css" href="styles/tailwind.css" />
    <link data-trunk rel="css" href="styles/ui.css" />
    <link data-trunk rel="css" href="styles/latex-repair-assistant.css" />
    <link data-trunk rel="css" href="styles/assignment.css" />
    <script src="/api/env.js"></script>
    <link data-trunk rel="rust" data-bin="pdf-studio-web" data-wasm-opt="z" />
  </head>
  <body>
    <div id="boot-shell" role="status" aria-live="polite">
      <div class="boot-spinner" aria-hidden="true"></div>
      <div class="boot-title">PDF Studio</div>
      <div class="boot-sub">Loading workspace…</div>
    </div>
  </body>
</html>
"##;
