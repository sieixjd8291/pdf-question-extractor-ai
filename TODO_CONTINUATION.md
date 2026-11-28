# LaTeX Studio toolbar and Source controls

## Goal & Requirements
Refine the annotated LaTeX Studio controls without changing the theme, existing actions, or responsive pane behavior. Low-credit mode: complete one task this turn, then pause.

## Task Checklist
- [x] Task 1: Left-align project dropdown category headings and icon/label rows; keep row contents vertically centered (`crates/pdf-studio-xtask/src/resources/ui.rs`, `.latex-switcher-*`).
- [ ] Task 2: Move `.tex` download and Clear from toolbar buttons and overflow to the Source pane header. Keep Import accessible at all widths; preserve handlers and disabled states. Keep the Source title, line/cloud metadata, and contextual actions on one compact row, with adaptive labels/metadata for narrow panes (`crates/pdf-studio-web/src/tools/latex_studio.rs` and `crates/pdf-studio-xtask/src/resources/ui.rs`).
- [ ] Task 3: Align and compact the desktop sidebar and mobile Files toggles within the toolbar, preserving both toggle behaviors and their pressed states (`.latex-sidebar-toggle`, `.latex-mobile-files-toggle`, `crates/pdf-studio-xtask/src/resources/ui.rs`).

## Changes & Verification
- Task 1: Updated `.latex-switcher-menu .latex-switcher-item` to override generic toolbar centering; left-aligned headings and preserved label truncation, selection, and focus styles. No markup or event handling changed.
- Verification: `git diff --check` passed (Cargo unavailable). No browser checks or builds.
- Resume with Task 2: inspect `.latex-toolbar-file-actions` and `.latex-editor-pane .latex-pane-head`; move the existing handlers and controls into the Source header before removing the redundant overflow.
