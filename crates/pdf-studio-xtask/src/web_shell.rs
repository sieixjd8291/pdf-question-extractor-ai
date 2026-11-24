pub(crate) const INDEX: &str = r##"<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width,initial-scale=1.0,viewport-fit=cover,interactive-widget=resizes-content" />
    <meta name="theme-color" content="#f6f7f9" />
    <meta name="description" content="Extract examination, assignment, worksheet, and question-paper questions automatically with AI boundary detection, tight cropping, and export to PNG, JPG, SVG, and ZIP." />
    <link rel="preconnect" href="https://fonts.googleapis.com" />
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
    <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;600&display=swap" rel="stylesheet" />
    <link rel="preload" href="/fonts/handwriting/homemade-apple-latin-0.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="preload" href="/fonts/handwriting/cedarville-cursive-latin-0.woff2" as="font" type="font/woff2" crossorigin />
    <link id="handwriting-fonts" rel="stylesheet" href="/fonts/handwriting/fonts.css" />
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <title>PDF Studio</title>
    <link data-trunk rel="copy-file" href="../../public/favicon.svg" />
    <link data-trunk rel="copy-dir" href="../../public/fonts" />
    <link data-trunk rel="copy-dir" href="../../public/papers" />
    <link data-trunk rel="copy-dir" href="../../public/models" />
    <link data-trunk rel="css" href="styles/tailwind.css" />
    <link data-trunk rel="css" href="styles/ui.css" />
    <link data-trunk rel="css" href="styles/latex-repair-assistant.css" />
    <link data-trunk rel="css" href="styles/assignment.css" />
    <link data-trunk rel="rust" data-bin="pdf-studio-web" data-wasm-opt="0" />
  </head>
  <body></body>
</html>
"##;
