## Goal & Exact Issue
Restructure LaTeX Studio file management cleanly:
- Keep **Dashboard** (`crates/pdf-studio-web/src/components/dashboard.rs`) as a clean Tool Launcher only (5 tool cards, no embedded LaTeX project/folder CRUD).
- Move all **Folder & Project management** into **LaTeX Studio** with 2 modes driven by `opened_project_id: RwSignal<Option<String>>`:
  1. **Projects Hub (`None`)**: Left folder rail (`All Projects`, `Unfiled`, user folders), search/sort toolbar, Import / Import local, `+ New Project`, structured project table (`Open`, `Rename`, `Move to Folder`, `Export .zip`, `Delete`).
  2. **Project Editor (`Some(id)`)**: Header breadcrumb `← Projects / [Folder] / Project ▾` switcher, scoped single-project File Explorer (virtual subfolders from relative paths, `Main` badge, `.tex`/`.bib`/`.sty`/`.cls`/`.bst`/`.txt` support), compiling `main_file_id` with sibling `context_files`.
- Maintain 100% backward compatibility with `LatexWorkspaceState`, `localStorage`, and Supabase `CloudManifestDoc`.

## Task Checklist
- [x] Task 1: Core Workspace Model (`crates/pdf-studio-core/src/workspace.rs`)
  - [x] Add `#[serde(default, skip_serializing_if = "Option::is_none")] pub main_file_id: Option<String>` to `LatexProjectNode` and `ManifestProjectNode` (preserve in manifest conversion & `merge_workspaces`)
  - [x] Add `resolve_main_file_id(&LatexProjectNode) -> Option<String>` and `set_project_main_file(tree, project_id, file_id, now)` helpers
  - [x] Update `sanitize_file_name` to allow clean relative paths (e.g. `sections/intro.tex`, stripping `..`/leading slashes) and companion LaTeX extensions (`.tex`, `.bib`, `.sty`, `.cls`, `.bst`, `.txt`), defaulting extensionless names to `.tex`
- [x] Task 2: Shared Workspace Actions (`crates/pdf-studio-web/src/workspace_actions.rs`)
  - [x] Create `workspace_actions.rs` centralizing `commit_workspace` (local vs cloud save + revision bump), folder/project/file CRUD helpers, and project `.zip` export
  - [x] Export `pub mod workspace_actions;` in `crates/pdf-studio-web/src/lib.rs` (and `main.rs` if binary crate declares modules)
- [ ] Task 3: Clean Tool-Launcher Dashboard (`crates/pdf-studio-web/src/components/dashboard.rs` & `app.rs`)
  - [ ] Remove embedded projects/folders browser, dialogs, and search from `Dashboard` so it renders only the 5 tool launcher cards cleanly
  - [ ] Ensure clicking LaTeX Studio enters `AppMode::LatexStudio` with `opened_project_id = None`
- [ ] Task 4: Dedicated Projects Hub (`crates/pdf-studio-web/src/components/latex_projects_hub.rs` & `components/mod.rs`)
  - [ ] Build `LatexProjectsHub` with left folder rail, search/sort toolbar, project table, Move-to-Folder modal, Rename/Delete/Import modals, and `Import local` cloud merge
- [ ] Task 5: Scoped LaTeX Studio Editor & Styles (`crates/pdf-studio-web/src/tools/latex_studio.rs` & `crates/pdf-studio-web/styles/`)
  - [ ] Render `LatexProjectsHub` when `opened_project_id.is_none()` and scoped single-project IDE when `Some(id)`
  - [ ] Replace global multi-project sidebar with single-project virtual folder tree, `← Projects` breadcrumb/switcher, and `main_file_id` compile target
  - [ ] Add clean CSS styles for Projects Hub rail/table and scoped file tree

## Changes & Verification
- Modified `crates/pdf-studio-core/src/workspace.rs`: added `main_file_id` to `LatexProjectNode`/`ManifestProjectNode`, preserved across `strip_file_contents`, `rebuild_tree_from_manifest`, `merge_workspaces`, `fresh_workspace_with_seed`, `add_project`, `remove_tree_node`; added `resolve_main_file_id` & `set_project_main_file`; updated `sanitize_file_name` for relative paths & companion extensions (`.tex`/`.bib`/`.sty`/`.cls`/`.bst`/`.txt`).
- Updated struct literals in `crates/pdf-studio-core/src/archive_import.rs`, `crates/pdf-studio-core/src/lib.rs` (+ assertions), and `crates/pdf-studio-web/src/storage.rs`.
- Added `crates/pdf-studio-web/src/workspace_actions.rs` (`find_project_with_folder`, `commit_workspace`, folder/project/file CRUD, `duplicate_file_in_project`, `set_main_file_in_project`, `export_project_zip`) and exported it in `crates/pdf-studio-web/src/lib.rs`.
- Verification: `cargo` unavailable in sandbox (`CARGO_MISSING`); `git diff --check` passed (exit 0). Local/CI `cargo check -p pdf-studio-core -p pdf-studio-web` still required.
