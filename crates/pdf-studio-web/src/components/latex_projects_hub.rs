//! Dedicated LaTeX Studio Projects & Folders Hub (Overleaf-style).
//! Displayed when `opened_project_id` is `None` inside LaTeX Studio.

use crate::components::import_modal::ImportWorkspaceModal;
use crate::components::modal::ConfirmDialog;
use crate::components::toast::use_toast;
use crate::icons::{Icon, IconKind};
use crate::storage::{
    clear_local_workspace, has_local_workspace_items, load_local_workspace, next_uid, now_ms,
};
use crate::supabase::use_auth;
use crate::workspace_actions::{
    commit_workspace, create_folder_in_workspace, create_project_in_workspace,
    delete_node_in_workspace, export_project_zip, move_project_in_workspace,
    rename_node_in_workspace,
};
use leptos::prelude::*;
use pdf_studio_core::archive_import::{
    integrate_imported_files, ExtractedCodeFile, IntegrationOptions,
};
use pdf_studio_core::workspace::{
    find_project, merge_workspaces, relative_time_label, LatexFolderNode, LatexRootNode,
    LatexWorkspaceState,
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
enum HubFilter {
    AllFolders,
    All,
    Unfiled,
    Folder(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    UpdatedDesc,
    NameAsc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameDialogMode {
    NewFolder,
    NewProject,
    Rename,
}

#[derive(Debug, Clone)]
struct NameDialogState {
    mode: NameDialogMode,
    target_id: Option<String>,
}

#[derive(Debug, Clone)]
struct MoveDialogState {
    project_id: String,
    project_name: String,
    current_folder_id: Option<String>,
}

#[derive(Debug, Clone)]
struct DeletePromptState {
    is_folder: bool,
    id: String,
    label: String,
    extra: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProjectRow {
    id: String,
    name: String,
    file_count: usize,
    updated_at: u64,
    folder_id: Option<String>,
    folder_name: Option<String>,
}

#[component]
pub fn LatexProjectsHub(
    workspace: RwSignal<LatexWorkspaceState>,
    on_open_project: Callback<String>,
) -> impl IntoView {
    let toast = use_toast();
    let auth = use_auth();

    let filter = RwSignal::new(HubFilter::AllFolders);
    let folders_open = RwSignal::new(false);
    let folders_toggle = NodeRef::<leptos::html::Button>::new();
    let select_filter = move |next: HubFilter| {
        filter.set(next);
        if folders_open.get_untracked() {
            folders_open.set(false);
            if let Some(button) = folders_toggle.get_untracked() {
                let _ = button.focus();
            }
        }
    };
    let sort_by = RwSignal::new(SortBy::UpdatedDesc);
    let query = RwSignal::new(String::new());
    let name_dialog = RwSignal::new(Option::<NameDialogState>::None);
    let name_input = RwSignal::new(String::new());
    let move_dialog = RwSignal::new(Option::<MoveDialogState>::None);
    let delete_prompt = RwSignal::new(Option::<DeletePromptState>::None);
    let import_open = RwSignal::new(false);
    let local_import_available = RwSignal::new(has_local_workspace_items());

    Effect::new(move |_| {
        let _ = auth.user.get();
        local_import_available.set(has_local_workspace_items());
    });

    let open_name_dialog = move |mode: NameDialogMode, target_id: Option<String>, initial: &str| {
        name_input.set(initial.to_string());
        name_dialog.set(Some(NameDialogState { mode, target_id }));
    };

    let submit_name_dialog = move || {
        let Some(dlg) = name_dialog.get() else { return };
        let raw = name_input.get();
        if raw.trim().is_empty() {
            return;
        }
        let user = auth.user.get_untracked();
        match dlg.mode {
            NameDialogMode::NewFolder => {
                if let Some(folder) = create_folder_in_workspace(workspace, user, &raw) {
                    let fname = folder.name.clone();
                    select_filter(HubFilter::Folder(folder.id));
                    toast.success(format!("Folder “{fname}” created."));
                }
            }
            NameDialogMode::NewProject => {
                if let Some(proj) =
                    create_project_in_workspace(workspace, user, dlg.target_id.as_deref(), &raw)
                {
                    let pname = proj.name.clone();
                    toast.success(format!("Project “{pname}” created."));
                    on_open_project.run(proj.id);
                }
            }
            NameDialogMode::Rename => {
                if let Some(ref tid) = dlg.target_id {
                    if let Some(renamed) =
                        rename_node_in_workspace(workspace, user, tid, &raw, false)
                    {
                        toast.success(format!("Renamed to “{renamed}”."));
                    }
                }
            }
        }
        name_dialog.set(None);
    };

    let execute_delete = Callback::new(move |_| {
        let Some(prompt) = delete_prompt.get() else {
            return;
        };
        let user = auth.user.get_untracked();
        let _ = delete_node_in_workspace(workspace, user, &prompt.id);
        if prompt.is_folder {
            if matches!(filter.get_untracked(), HubFilter::Folder(ref fid) if fid == &prompt.id) {
                filter.set(HubFilter::AllFolders);
            }
        }
        delete_prompt.set(None);
        toast.info(format!("Deleted “{}”.", prompt.label));
    });

    let handle_import = Callback::new(
        move |(files, opts): (Vec<ExtractedCodeFile>, IntegrationOptions)| {
            let tree = workspace.get_untracked().tree;
            let (next_tree, active_id, opened_proj_id) =
                integrate_imported_files(&tree, &files, &opts, now_ms(), next_uid);
            let user = auth.user.get_untracked();
            commit_workspace(workspace, user, next_tree, active_id, HashSet::new());
            import_open.set(false);
            toast.success(format!(
                "Imported {} file{}.",
                files.len(),
                if files.len() == 1 { "" } else { "s" }
            ));
            if let Some(pid) = opened_proj_id {
                on_open_project.run(pid);
            }
        },
    );

    view! {
        <div class="hub-page animate-fadeIn" class:hub-folders-open=move || folders_open.get()>
            <button
                type="button"
                class="btn secondary hub-folders-toggle"
                node_ref=folders_toggle
                aria-controls="hub-folder-navigation"
                aria-expanded=move || folders_open.get().to_string()
                on:click=move |_| folders_open.update(|open| *open = !*open)
            >
                {move || if folders_open.get() {
                    view! { <Icon kind=IconKind::ArrowLeft size=16 /> "Back to workspace" }.into_any()
                } else {
                    view! { <Icon kind=IconKind::FolderOpen size=16 /> "Browse folders" }.into_any()
                }}
            </button>
            <aside id="hub-folder-navigation" class="hub-rail" aria-label="Project folders">
                <div class="hub-rail-group">
                    {move || {
                        let tree = workspace.get().tree;
                        let folder_count = tree
                            .iter()
                            .filter(|n| matches!(n, LatexRootNode::Folder(_)))
                            .count();
                        let total_projects: usize = tree
                            .iter()
                            .map(|n| match n {
                                LatexRootNode::Project(_) => 1,
                                LatexRootNode::Folder(f) => f.projects.len(),
                            })
                            .sum();
                        let unfiled_count = tree
                            .iter()
                            .filter(|n| matches!(n, LatexRootNode::Project(_)))
                            .count();
                        let curr = filter.get();
                        view! {
                            <button
                                type="button"
                                class=if curr == HubFilter::AllFolders { "hub-rail-item active" } else { "hub-rail-item" }
                                aria-pressed=(curr == HubFilter::AllFolders).to_string()
                                on:click=move |_| select_filter(HubFilter::AllFolders)
                            >
                                <span class="hub-rail-item-label">
                                    <Icon kind=IconKind::FolderOpen size=15 />
                                    <span>"All folders"</span>
                                </span>
                                <span class="hub-rail-count">{folder_count}</span>
                            </button>
                            <button
                                type="button"
                                class=if curr == HubFilter::All { "hub-rail-item active" } else { "hub-rail-item" }
                                aria-pressed=(curr == HubFilter::All).to_string()
                                on:click=move |_| select_filter(HubFilter::All)
                            >
                                <span class="hub-rail-item-label">
                                    <Icon kind=IconKind::Layers size=15 />
                                    <span>"All projects"</span>
                                </span>
                                <span class="hub-rail-count">{total_projects}</span>
                            </button>
                            <button
                                type="button"
                                class=if curr == HubFilter::Unfiled { "hub-rail-item active" } else { "hub-rail-item" }
                                aria-pressed=(curr == HubFilter::Unfiled).to_string()
                                on:click=move |_| select_filter(HubFilter::Unfiled)
                            >
                                <span class="hub-rail-item-label">
                                    <Icon kind=IconKind::FileCode2 size=15 />
                                    <span>"Unfiled"</span>
                                </span>
                                <span class="hub-rail-count">{unfiled_count}</span>
                            </button>
                        }
                    }}
                </div>

                <div class="hub-rail-section-head">
                    <span>"Folders"</span>
                    <button
                        type="button"
                        class="hub-icon-btn"
                        title="New folder"
                        aria-label="New folder"
                        on:click=move |_| open_name_dialog(NameDialogMode::NewFolder, None, "folder")
                    >
                        <Icon kind=IconKind::FolderPlus size=14 />
                    </button>
                </div>

                <div class="hub-rail-folders">
                    {move || {
                        let mut folders: Vec<LatexFolderNode> = workspace
                            .get()
                            .tree
                            .iter()
                            .filter_map(|n| match n {
                                LatexRootNode::Folder(f) => Some(f.clone()),
                                _ => None,
                            })
                            .collect();
                        folders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

                        if folders.is_empty() {
                            return view! {
                                <div class="hub-rail-empty">"No folders yet"</div>
                            }.into_any();
                        }

                        let curr = filter.get();
                        folders
                            .into_iter()
                            .map(|folder| {
                                let is_active = matches!(&curr, HubFilter::Folder(id) if id == &folder.id);
                                let fid_sel = folder.id.clone();
                                let fid_ren = folder.id.clone();
                                let fname_ren = folder.name.clone();
                                let fid_del = folder.id.clone();
                                let fname_del = folder.name.clone();
                                let pcount = folder.projects.len();
                                view! {
                                    <div class=if is_active { "hub-rail-folder active" } else { "hub-rail-folder" }>
                                        <button
                                            type="button"
                                            class="hub-rail-folder-btn"
                                            aria-pressed=is_active.to_string()
                                            on:click=move |_| select_filter(HubFilter::Folder(fid_sel.clone()))
                                        >
                                            <Icon kind=if is_active { IconKind::FolderOpen } else { IconKind::Folder } size=15 />
                                            <span class="hub-rail-folder-name">{folder.name.clone()}</span>
                                            <span class="hub-rail-count">{pcount}</span>
                                        </button>
                                        <div class="hub-rail-folder-actions">
                                            <button
                                                type="button"
                                                class="hub-icon-btn"
                                                title="Rename folder"
                                                aria-label="Rename folder"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    open_name_dialog(NameDialogMode::Rename, Some(fid_ren.clone()), &fname_ren);
                                                }
                                            >
                                                <Icon kind=IconKind::Pencil size=12 />
                                            </button>
                                            <button
                                                type="button"
                                                class="hub-icon-btn danger"
                                                title="Delete folder"
                                                aria-label="Delete folder"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    let extra = if pcount > 0 {
                                                        format!("This deletes the folder and all {pcount} project{} inside it.", if pcount == 1 { "" } else { "s" })
                                                    } else {
                                                        "This empty folder will be permanently deleted.".to_string()
                                                    };
                                                    delete_prompt.set(Some(DeletePromptState {
                                                        is_folder: true,
                                                        id: fid_del.clone(),
                                                        label: fname_del.clone(),
                                                        extra,
                                                    }));
                                                }
                                            >
                                                <Icon kind=IconKind::Trash2 size=12 />
                                            </button>
                                        </div>
                                    </div>
                                }
                            })
                            .collect_view()
                            .into_any()
                    }}
                </div>
            </aside>

            <section class="hub-main" aria-label="LaTeX projects">
                <header class="hub-header">
                    <div class="hub-header-title">
                        <h1>
                            {move || match filter.get() {
                                HubFilter::AllFolders => "All folders".to_string(),
                                HubFilter::All => "All projects".to_string(),
                                HubFilter::Unfiled => "Unfiled projects".to_string(),
                                HubFilter::Folder(fid) => workspace
                                    .get()
                                    .tree
                                    .into_iter()
                                    .find_map(|n| match n {
                                        LatexRootNode::Folder(f) if f.id == fid => Some(f.name),
                                        _ => None,
                                    })
                                    .unwrap_or_else(|| "Folder".to_string()),
                            }}
                        </h1>
                        <span class="hub-storage-pill">
                            <Icon kind=IconKind::Cloud size=12 />
                            <span>
                                {move || if auth.user.get().is_some() {
                                    "Cloud synced"
                                } else {
                                    "Local device storage"
                                }}
                            </span>
                        </span>
                    </div>

                    <div class="hub-toolbar">
                        <div class="hub-search">
                            <Icon kind=IconKind::Search size=14 />
                            <input
                                type="text"
                                prop:value=move || query.get()
                                placeholder="Search projects…"
                                aria-label="Search projects"
                                on:input=move |ev| query.set(event_target_value(&ev))
                            />
                        </div>

                        <select
                            class="hub-sort-select"
                            aria-label="Sort projects"
                            on:change=move |ev| {
                                let v = event_target_value(&ev);
                                sort_by.set(if v == "name" { SortBy::NameAsc } else { SortBy::UpdatedDesc });
                            }
                        >
                            <option value="updated" selected=move || sort_by.get() == SortBy::UpdatedDesc>
                                "Last modified"
                            </option>
                            <option value="name" selected=move || sort_by.get() == SortBy::NameAsc>
                                "Name (A–Z)"
                            </option>
                        </select>

                        {move || (auth.user.get().is_some() && local_import_available.get()).then(|| view! {
                            <button
                                type="button"
                                class="btn quiet btn-sm hub-import-local"
                                title="Merge locally saved projects into your cloud account"
                                on:click=move |_| {
                                    let local_ws = load_local_workspace();
                                    if local_ws.tree.is_empty() {
                                        local_import_available.set(false);
                                        return;
                                    }
                                    let current_ws = workspace.get_untracked();
                                    let merged = merge_workspaces(&current_ws, &local_ws, &HashMap::new());
                                    clear_local_workspace();
                                    local_import_available.set(false);
                                    commit_workspace(
                                        workspace,
                                        auth.user.get_untracked(),
                                        merged.tree,
                                        merged.active_file_id,
                                        HashSet::new(),
                                    );
                                    toast.success("Imported local projects into your cloud account.");
                                }
                            >
                                <Icon kind=IconKind::Cloud size=14 />
                                <span>"Import local"</span>
                            </button>
                        })}

                        <button
                            type="button"
                            class="btn quiet btn-sm"
                            on:click=move |_| import_open.set(true)
                        >
                            <Icon kind=IconKind::FolderArchive size=14 />
                            <span>"Import"</span>
                        </button>

                        <button
                            type="button"
                            class="btn primary btn-sm"
                            on:click=move |_| {
                                let target_folder = match filter.get() {
                                    HubFilter::Folder(fid) => Some(fid),
                                    _ => None,
                                };
                                open_name_dialog(NameDialogMode::NewProject, target_folder, "Untitled project");
                            }
                        >
                            <Icon kind=IconKind::Plus size=14 />
                            <span>"New project"</span>
                        </button>
                    </div>
                </header>

                <div class="hub-table-wrap">
                    {move || {
                        let ws = workspace.get();
                        let now = now_ms();
                        let active_filter = filter.get();
                        let q = query.get().trim().to_lowercase();

                        if active_filter == HubFilter::AllFolders {
                            let mut folders: Vec<LatexFolderNode> = ws
                                .tree
                                .iter()
                                .filter_map(|n| match n {
                                    LatexRootNode::Folder(f) => Some(f.clone()),
                                    _ => None,
                                })
                                .collect();

                            if !q.is_empty() {
                                folders.retain(|f| {
                                    f.name.to_lowercase().contains(&q)
                                        || f.projects
                                            .iter()
                                            .any(|p| p.name.to_lowercase().contains(&q))
                                });
                            }

                            match sort_by.get() {
                                SortBy::UpdatedDesc => folders.sort_by(|a, b| {
                                    let a_ts = a.projects.iter().map(|p| p.updated_at).max().unwrap_or(0);
                                    let b_ts = b.projects.iter().map(|p| p.updated_at).max().unwrap_or(0);
                                    b_ts.cmp(&a_ts)
                                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                                }),
                                SortBy::NameAsc => folders
                                    .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                            }

                            if folders.is_empty() {
                                let (heading, subtitle) = if !q.is_empty() {
                                    ("No matching folders", "Try a different search term or create a new folder.")
                                } else {
                                    ("No folders yet", "Create a folder to organize your LaTeX projects.")
                                };
                                return view! {
                                    <div class="projects-empty">
                                        <Icon kind=IconKind::Folder size=30 />
                                        <h2>{heading}</h2>
                                        <p>{subtitle}</p>
                                        {q.is_empty().then(|| view! {
                                            <button
                                                type="button"
                                                class="btn primary btn-sm"
                                                on:click=move |_| {
                                                    open_name_dialog(NameDialogMode::NewFolder, None, "folder");
                                                }
                                            >
                                                <Icon kind=IconKind::FolderPlus size=14 />
                                                <span>"New folder"</span>
                                            </button>
                                        })}
                                    </div>
                                }.into_any();
                            }

                            return view! {
                                <div class="hub-folders-grid" role="list" aria-label="Folders list">
                                    {folders.into_iter().map(|folder| {
                                        let fid_open = folder.id.clone();
                                        let fid_ren = folder.id.clone();
                                        let fname_ren = folder.name.clone();
                                        let fid_del = folder.id.clone();
                                        let fname_del = folder.name.clone();
                                        let pcount = folder.projects.len();
                                        let latest_ts = folder.projects.iter().map(|p| p.updated_at).max();
                                        let updated_label = latest_ts
                                            .map(|ts| relative_time_label(ts, now))
                                            .unwrap_or_else(|| "Empty".to_string());
                                        let mut preview_projects = folder.projects.clone();
                                        preview_projects.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                                        let extra_count = preview_projects.len().saturating_sub(3);
                                        preview_projects.truncate(3);

                                        view! {
                                            <div
                                                class="hub-folder-card"
                                                role="listitem"
                                                on:click=move |_| filter.set(HubFilter::Folder(fid_open.clone()))
                                            >
                                                <div class="hub-folder-card-head">
                                                    <button type="button" class="hub-folder-card-title hub-open-button">
                                                        <Icon kind=IconKind::Folder size=17 />
                                                        <span>{folder.name}</span>
                                                    </button>
                                                    <div class="hub-folder-card-actions" on:click=move |ev| ev.stop_propagation()>
                                                        <button
                                                            type="button"
                                                            class="hub-icon-btn"
                                                            title="Rename folder"
                                                            aria-label="Rename folder"
                                                            on:click=move |_| {
                                                                open_name_dialog(NameDialogMode::Rename, Some(fid_ren.clone()), &fname_ren);
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Pencil size=13 />
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="hub-icon-btn danger"
                                                            title="Delete folder"
                                                            aria-label="Delete folder"
                                                            on:click=move |_| {
                                                                let extra = if pcount > 0 {
                                                                    format!("This deletes the folder and all {pcount} project{} inside it.", if pcount == 1 { "" } else { "s" })
                                                                } else {
                                                                    "This empty folder will be permanently deleted.".to_string()
                                                                };
                                                                delete_prompt.set(Some(DeletePromptState {
                                                                    is_folder: true,
                                                                    id: fid_del.clone(),
                                                                    label: fname_del.clone(),
                                                                    extra,
                                                                }));
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Trash2 size=13 />
                                                        </button>
                                                    </div>
                                                </div>

                                                <div class="hub-folder-card-projects">
                                                    {if preview_projects.is_empty() {
                                                        view! {
                                                            <span class="hub-folder-card-empty">"No projects in this folder yet"</span>
                                                        }.into_any()
                                                    } else {
                                                        view! {
                                                            {preview_projects.into_iter().map(|proj| {
                                                                let pid = proj.id.clone();
                                                                view! {
                                                                    <button
                                                                        type="button"
                                                                        class="hub-folder-project-chip"
                                                                        on:click=move |ev| {
                                                                            ev.stop_propagation();
                                                                            on_open_project.run(pid.clone());
                                                                        }
                                                                    >
                                                                        <Icon kind=IconKind::FileCode2 size=13 />
                                                                        <span>{proj.name}</span>
                                                                    </button>
                                                                }
                                                            }).collect_view()}
                                                            {(extra_count > 0).then(|| view! {
                                                                <span class="hub-folder-card-more">
                                                                    {format!("+{extra_count} more project{}", if extra_count == 1 { "" } else { "s" })}
                                                                </span>
                                                            })}
                                                        }.into_any()
                                                    }}
                                                </div>

                                                <div class="hub-folder-card-foot">
                                                    <span>{format!("{pcount} project{}", if pcount == 1 { "" } else { "s" })}</span>
                                                    <span>{updated_label}</span>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any();
                        }

                        let mut rows: Vec<ProjectRow> = Vec::new();
                        for node in &ws.tree {
                            match node {
                                LatexRootNode::Project(p) => {
                                    rows.push(ProjectRow {
                                        id: p.id.clone(),
                                        name: p.name.clone(),
                                        file_count: p.files.len(),
                                        updated_at: p.updated_at,
                                        folder_id: None,
                                        folder_name: None,
                                    });
                                }
                                LatexRootNode::Folder(f) => {
                                    for p in &f.projects {
                                        rows.push(ProjectRow {
                                            id: p.id.clone(),
                                            name: p.name.clone(),
                                            file_count: p.files.len(),
                                            updated_at: p.updated_at,
                                            folder_id: Some(f.id.clone()),
                                            folder_name: Some(f.name.clone()),
                                        });
                                    }
                                }
                            }
                        }

                        rows.retain(|r| match &active_filter {
                            HubFilter::AllFolders | HubFilter::All => true,
                            HubFilter::Unfiled => r.folder_id.is_none(),
                            HubFilter::Folder(fid) => r.folder_id.as_deref() == Some(fid.as_str()),
                        });

                        if !q.is_empty() {
                            rows.retain(|r| {
                                r.name.to_lowercase().contains(&q)
                                    || r.folder_name
                                        .as_deref()
                                        .map(|fnm| fnm.to_lowercase().contains(&q))
                                        .unwrap_or(false)
                            });
                        }

                        match sort_by.get() {
                            SortBy::UpdatedDesc => rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
                            SortBy::NameAsc => rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                        }

                        if rows.is_empty() {
                            let target_folder = match active_filter {
                                HubFilter::Folder(fid) => Some(fid),
                                _ => None,
                            };
                            let (heading, subtitle) = if !q.is_empty() {
                                ("No matching projects", "Try a different search term or switch folders.")
                            } else if target_folder.is_some() {
                                ("This folder is empty", "Create a project here or move an existing project into this folder.")
                            } else {
                                ("No projects yet", "Create your first LaTeX project or import an existing archive.")
                            };
                            return view! {
                                <div class="projects-empty">
                                    <Icon kind=IconKind::FileCode2 size=30 />
                                    <h2>{heading}</h2>
                                    <p>{subtitle}</p>
                                    {q.is_empty().then(|| view! {
                                        <button
                                            type="button"
                                            class="btn primary btn-sm"
                                            on:click=move |_| {
                                                open_name_dialog(NameDialogMode::NewProject, target_folder.clone(), "Untitled project");
                                            }
                                        >
                                            <Icon kind=IconKind::Plus size=14 />
                                            <span>"New project"</span>
                                        </button>
                                    })}
                                </div>
                            }.into_any();
                        }

                        view! {
                            <div class="hub-table" role="table" aria-label="Projects list">
                                <div class="hub-table-head" role="row">
                                    <span role="columnheader">"Project"</span>
                                    <span role="columnheader">"Folder"</span>
                                    <span role="columnheader">"Files"</span>
                                    <span role="columnheader">"Modified"</span>
                                    <span role="columnheader" class="hub-col-actions">"Actions"</span>
                                </div>
                                {rows.into_iter().map(|row| {
                                    let pid_open = row.id.clone();
                                    let pid_move = row.id.clone();
                                    let pname_move = row.name.clone();
                                    let pfolder_move = row.folder_id.clone();
                                    let pid_zip = row.id.clone();
                                    let pid_ren = row.id.clone();
                                    let pname_ren = row.name.clone();
                                    let pid_del = row.id.clone();
                                    let pname_del = row.name.clone();
                                    let fcount = row.file_count;
                                    let folder_label = row.folder_name.clone().unwrap_or_else(|| "Unfiled".to_string());
                                    let updated_label = relative_time_label(row.updated_at, now);

                                    view! {
                                        <div
                                            class="hub-table-row"
                                            role="row"
                                            on:click=move |_| on_open_project.run(pid_open.clone())
                                        >
                                            <span class="hub-cell-name" role="cell">
                                                <button type="button" class="hub-open-button">
                                                    <Icon kind=IconKind::FileCode2 size=16 />
                                                    <span class="hub-project-name">{row.name}</span>
                                                </button>
                                            </span>
                                            <span class="hub-cell-folder" role="cell">
                                                <span class=if row.folder_name.is_some() { "hub-folder-badge" } else { "hub-folder-badge unfiled" }>
                                                    {folder_label}
                                                </span>
                                            </span>
                                            <span class="hub-cell-meta" role="cell">
                                                {format!("{fcount} file{}", if fcount == 1 { "" } else { "s" })}
                                            </span>
                                            <span class="hub-cell-meta" role="cell">{updated_label}</span>
                                            <span class="hub-cell-actions" role="cell" on:click=move |ev| ev.stop_propagation()>
                                                <button
                                                    type="button"
                                                    class="hub-icon-btn"
                                                    title="Move to folder"
                                                    aria-label="Move to folder"
                                                    on:click=move |_| {
                                                        move_dialog.set(Some(MoveDialogState {
                                                            project_id: pid_move.clone(),
                                                            project_name: pname_move.clone(),
                                                            current_folder_id: pfolder_move.clone(),
                                                        }));
                                                    }
                                                >
                                                    <Icon kind=IconKind::FolderInput size=14 />
                                                </button>
                                                <button
                                                    type="button"
                                                    class="hub-icon-btn"
                                                    title="Export project (.zip)"
                                                    aria-label="Export project as ZIP"
                                                    on:click=move |_| {
                                                        let tree = workspace.get_untracked().tree;
                                                        if let Some(proj) = find_project(&tree, &pid_zip) {
                                                            match export_project_zip(proj) {
                                                                Ok(fname) => toast.success(format!("Exported {fname}")),
                                                                Err(e) => toast.error(e),
                                                            }
                                                        }
                                                    }
                                                >
                                                    <Icon kind=IconKind::Download size=14 />
                                                </button>
                                                <button
                                                    type="button"
                                                    class="hub-icon-btn"
                                                    title="Rename project"
                                                    aria-label="Rename project"
                                                    on:click=move |_| {
                                                        open_name_dialog(NameDialogMode::Rename, Some(pid_ren.clone()), &pname_ren);
                                                    }
                                                >
                                                    <Icon kind=IconKind::Pencil size=14 />
                                                </button>
                                                <button
                                                    type="button"
                                                    class="hub-icon-btn danger"
                                                    title="Delete project"
                                                    aria-label="Delete project"
                                                    on:click=move |_| {
                                                        delete_prompt.set(Some(DeletePromptState {
                                                            is_folder: false,
                                                            id: pid_del.clone(),
                                                            label: pname_del.clone(),
                                                            extra: format!(
                                                                "This permanently deletes the project and its {fcount} file{}.",
                                                                if fcount == 1 { "" } else { "s" }
                                                            ),
                                                        }));
                                                    }
                                                >
                                                    <Icon kind=IconKind::Trash2 size=14 />
                                                </button>
                                            </span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                </div>
            </section>

            {move || name_dialog.get().map(|dlg| {
                let (title, label, confirm_txt) = match dlg.mode {
                    NameDialogMode::NewFolder => ("New folder", "Folder name", "Create"),
                    NameDialogMode::NewProject => ("New project", "Project name", "Create"),
                    NameDialogMode::Rename => ("Rename", "New name", "Rename"),
                };
                view! {
                    <div
                        class="modal-backdrop"
                        on:click=move |ev| {
                            if ev.target() == ev.current_target() {
                                name_dialog.set(None);
                            }
                        }
                    >
                        <div
                            class="modal-panel sm latex-name-dialog"
                            role="dialog"
                            aria-modal="true"
                            aria-labelledby="hub-name-title"
                            on:click=move |ev| ev.stop_propagation()
                        >
                            <h2 id="hub-name-title">{title}</h2>
                            <label>
                                {label}
                                <input
                                    type="text"
                                    prop:value=move || name_input.get()
                                    on:input=move |ev| name_input.set(event_target_value(&ev))
                                    on:keydown=move |ev| {
                                        if ev.is_composing() || ev.key_code() == 229 {
                                            return;
                                        }
                                        if ev.key() == "Enter" {
                                            ev.prevent_default();
                                            submit_name_dialog();
                                        } else if ev.key() == "Escape" {
                                            name_dialog.set(None);
                                        }
                                    }
                                />
                            </label>
                            <footer>
                                <button type="button" class="btn quiet" on:click=move |_| name_dialog.set(None)>"Cancel"</button>
                                <button
                                    type="button"
                                    class="btn primary"
                                    disabled=move || name_input.get().trim().is_empty()
                                    on:click=move |_| submit_name_dialog()
                                >
                                    {confirm_txt}
                                </button>
                            </footer>
                        </div>
                    </div>
                }
            })}

            {move || move_dialog.get().map(|md| {
                let mut folders: Vec<LatexFolderNode> = workspace
                    .get()
                    .tree
                    .iter()
                    .filter_map(|n| match n {
                        LatexRootNode::Folder(f) => Some(f.clone()),
                        _ => None,
                    })
                    .collect();
                folders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                let pid_root = md.project_id.clone();
                let is_root = md.current_folder_id.is_none();
                let has_folders = !folders.is_empty();

                view! {
                    <div
                        class="modal-backdrop"
                        on:click=move |ev| {
                            if ev.target() == ev.current_target() {
                                move_dialog.set(None);
                            }
                        }
                    >
                        <div
                            class="modal-panel sm hub-move-dialog"
                            role="dialog"
                            aria-modal="true"
                            aria-labelledby="hub-move-title"
                            on:click=move |ev| ev.stop_propagation()
                        >
                            <header class="hub-move-head">
                                <div class="hub-move-head-copy">
                                    <h2 id="hub-move-title">{format!("Move “{}”", md.project_name)}</h2>
                                    <p class="hub-move-sub">"Choose a destination folder for this project."</p>
                                </div>
                                <button
                                    type="button"
                                    class="hub-icon-btn hub-move-close"
                                    title="Close"
                                    aria-label="Close"
                                    on:click=move |_| move_dialog.set(None)
                                >
                                    <span aria-hidden="true">"×"</span>
                                </button>
                            </header>

                            <div class="hub-move-list" role="listbox" aria-label="Destination folders">
                                <button
                                    type="button"
                                    role="option"
                                    aria-selected=if is_root { "true" } else { "false" }
                                    class=if is_root { "hub-move-option active" } else { "hub-move-option" }
                                    on:click=move |_| {
                                        move_project_in_workspace(workspace, auth.user.get_untracked(), &pid_root, None);
                                        move_dialog.set(None);
                                        toast.success("Moved project to Unfiled.");
                                    }
                                >
                                    <span class="hub-move-opt-icon">
                                        <Icon kind=IconKind::Layers size=15 />
                                    </span>
                                    <span class="hub-move-opt-name">"Unfiled (Root)"</span>
                                    <span class="hub-move-opt-right">
                                        {is_root.then(|| view! {
                                            <span class="hub-move-current-pill">
                                                <Icon kind=IconKind::Check size=13 />
                                                <span>"Current"</span>
                                            </span>
                                        })}
                                    </span>
                                </button>

                                {has_folders.then(|| view! {
                                    <div class="hub-move-section-label">"Folders"</div>
                                })}

                                {folders.into_iter().map(|f| {
                                    let is_curr = md.current_folder_id.as_deref() == Some(f.id.as_str());
                                    let pid_f = md.project_id.clone();
                                    let fid = f.id.clone();
                                    let fname = f.name.clone();
                                    let fname_toast = f.name.clone();
                                    let pcount = f.projects.len();
                                    view! {
                                        <button
                                            type="button"
                                            role="option"
                                            aria-selected=if is_curr { "true" } else { "false" }
                                            class=if is_curr { "hub-move-option active" } else { "hub-move-option" }
                                            on:click=move |_| {
                                                move_project_in_workspace(workspace, auth.user.get_untracked(), &pid_f, Some(&fid));
                                                move_dialog.set(None);
                                                toast.success(format!("Moved project to “{fname_toast}”."));
                                            }
                                        >
                                            <span class="hub-move-opt-icon">
                                                <Icon kind=if is_curr { IconKind::FolderOpen } else { IconKind::Folder } size=15 />
                                            </span>
                                            <span class="hub-move-opt-name">{fname}</span>
                                            <span class="hub-move-opt-right">
                                                {if is_curr {
                                                    view! {
                                                        <span class="hub-move-current-pill">
                                                            <Icon kind=IconKind::Check size=13 />
                                                            <span>"Current"</span>
                                                        </span>
                                                    }.into_any()
                                                } else {
                                                    view! {
                                                        <span class="hub-move-opt-count">
                                                            {format!("{pcount}")}
                                                        </span>
                                                    }.into_any()
                                                }}
                                            </span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>

                            <footer class="hub-move-foot">
                                <button type="button" class="btn quiet btn-sm" on:click=move |_| move_dialog.set(None)>"Cancel"</button>
                            </footer>
                        </div>
                    </div>
                }
            })}

            {move || delete_prompt.get().map(|prompt| view! {
                <ConfirmDialog
                    title=format!("Delete “{}”?", prompt.label)
                    message=prompt.extra
                    confirm_label="Delete"
                    danger=true
                    on_confirm=execute_delete
                    on_close=Callback::new(move |_| delete_prompt.set(None))
                />
            })}

            <ImportWorkspaceModal
                is_open=import_open
                active_project=Signal::derive(|| None)
                on_import=handle_import
                on_close=Callback::new(move |_| import_open.set(false))
            />
        </div>
    }
}
