//! Dashboard projects browser, cloud sync coordinator, archive importer trigger,
//! and 5 tool launcher cards (`Dashboard.tsx` port).

use crate::components::import_modal::ImportWorkspaceModal;
use crate::components::modal::ConfirmDialog;
use crate::components::toast::use_toast;
use crate::icons::{Icon, IconKind};
use crate::storage::{
    clear_local_workspace, has_local_workspace_items, load_local_workspace, next_uid, now_ms,
    save_local_workspace,
};
use crate::supabase::{enqueue_cloud_save, use_auth};
use leptos::prelude::*;
use pdf_studio_core::archive_import::{
    integrate_imported_files, ExtractedCodeFile, IntegrationOptions,
};
use pdf_studio_core::types::AppMode;
use pdf_studio_core::workspace::{
    add_folder, add_project, find_file_location, first_file_id, merge_workspaces,
    relative_time_label, remove_tree_node, rename_tree_node, sanitize_folder_name, unique_name,
    LatexFolderNode, LatexRootNode, LatexWorkspaceState,
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProjectsView {
    Home,
    Folder(String),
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
struct DeletePromptState {
    is_folder: bool,
    id: String,
    label: String,
    extra: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FlatProject {
    id: String,
    name: String,
    file_count: usize,
    updated_at: u64,
    folder_id: Option<String>,
    folder_name: Option<String>,
}

#[component]
pub fn Dashboard(
    workspace: RwSignal<LatexWorkspaceState>,
    on_open_project: Callback<String>,
    on_change_mode: Callback<AppMode>,
) -> impl IntoView {
    let toast = use_toast();
    let auth = use_auth();

    let view_state = RwSignal::new(ProjectsView::Home);
    let query = RwSignal::new(String::new());
    let search_open = RwSignal::new(false);
    let name_dialog = RwSignal::new(Option::<NameDialogState>::None);
    let name_input = RwSignal::new(String::new());
    let delete_prompt = RwSignal::new(Option::<DeletePromptState>::None);
    let import_open = RwSignal::new(false);
    let local_import_available = RwSignal::new(has_local_workspace_items());

    Effect::new(move |_| {
        let _ = auth.user.get();
        local_import_available.set(has_local_workspace_items());
    });

    let commit_tree = move |next_tree: Vec<LatexRootNode>,
                            next_active: Option<String>,
                            deleted_ids: HashSet<String>| {
        let mut updated_ws = workspace.get_untracked();
        updated_ws.tree = next_tree;
        if next_active.is_some() {
            updated_ws.active_file_id = next_active;
        } else {
            updated_ws.active_file_id = updated_ws
                .active_file_id
                .filter(|id| find_file_location(&updated_ws.tree, id).is_some())
                .or_else(|| first_file_id(&updated_ws.tree));
        }
        workspace.set(updated_ws.clone());

        if let Some(u) = auth.user.get_untracked() {
            enqueue_cloud_save(u.uid, u.email, updated_ws, deleted_ids, |_| {});
        } else {
            save_local_workspace(&updated_ws);
            local_import_available.set(!updated_ws.tree.is_empty());
        }
    };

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
        let tree = workspace.get().tree;
        let now = now_ms();

        match dlg.mode {
            NameDialogMode::NewFolder => {
                let existing: Vec<&str> = tree
                    .iter()
                    .filter_map(|n| match n {
                        LatexRootNode::Folder(f) => Some(f.name.as_str()),
                        _ => None,
                    })
                    .collect();
                let clean = sanitize_folder_name(&raw);
                let desired = if clean.is_empty() { "folder" } else { &clean };
                let name = unique_name(&existing, desired);
                let (next_tree, folder) = add_folder(&tree, next_uid("dir"), name.clone(), now);
                commit_tree(next_tree, None, HashSet::new());
                view_state.set(ProjectsView::Folder(folder.id));
                toast.success(format!("Folder “{name}” created."));
            }
            NameDialogMode::NewProject => {
                let target_fid = dlg.target_id.as_deref();
                let existing: Vec<&str> = if let Some(fid) = target_fid {
                    tree.iter()
                        .find_map(|n| match n {
                            LatexRootNode::Folder(f) if f.id == fid => {
                                Some(f.projects.iter().map(|p| p.name.as_str()).collect())
                            }
                            _ => None,
                        })
                        .unwrap_or_default()
                } else {
                    tree.iter()
                        .filter_map(|n| match n {
                            LatexRootNode::Project(p) => Some(p.name.as_str()),
                            _ => None,
                        })
                        .collect()
                };
                let clean = sanitize_folder_name(&raw);
                let desired = if clean.is_empty() {
                    "Untitled project"
                } else {
                    &clean
                };
                let name = unique_name(&existing, desired);
                let (next_tree, proj) = add_project(
                    &tree,
                    target_fid,
                    next_uid("proj"),
                    next_uid("file"),
                    name.clone(),
                    now,
                );
                let first_fid = proj.files.first().map(|f| f.id.clone());
                commit_tree(next_tree, first_fid, HashSet::new());
                toast.success(format!("Project “{name}” created."));
            }
            NameDialogMode::Rename => {
                if let Some(ref tid) = dlg.target_id {
                    let clean = sanitize_folder_name(&raw);
                    if !clean.is_empty() {
                        let next_tree = rename_tree_node(&tree, tid, &clean, now);
                        commit_tree(next_tree, None, HashSet::new());
                        toast.success("Renamed.");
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
        let tree = workspace.get().tree;
        let (next_tree, removed_files) = remove_tree_node(&tree, &prompt.id, now_ms());
        if prompt.is_folder && view_state.get() == ProjectsView::Folder(prompt.id.clone()) {
            view_state.set(ProjectsView::Home);
        }
        commit_tree(next_tree, None, removed_files);
        toast.success("Deleted.");
    });

    let handle_import = Callback::new(
        move |(files, opts): (Vec<ExtractedCodeFile>, IntegrationOptions)| {
            let tree = workspace.get().tree;
            let (next_tree, first_fid, created_pid) =
                integrate_imported_files(&tree, &files, &opts, now_ms(), |prefix| next_uid(prefix));
            commit_tree(next_tree, first_fid, HashSet::new());
            toast.success(format!("Imported {} file(s).", files.len()));
            if let Some(pid) = created_pid {
                on_open_project.run(pid);
            }
        },
    );

    let mode_cards = [
        (
            AppMode::BookMapper,
            IconKind::BookOpen,
            "Chapter mapper",
            "Find chapters and page ranges in any book PDF, then split it into per-chapter files.",
            1,
        ),
        (
            AppMode::QuestionExtractor,
            IconKind::Scissors,
            "Question extractor",
            "Detect numbered questions in a PDF, crop them out, and export as JPG, PNG, PDF or ZIP.",
            3,
        ),
        (
            AppMode::LatexStudio,
            IconKind::FileCode2,
            "LaTeX studio",
            "Open the full workspace editor, or pick a project above to open just its files.",
            8,
        ),
        (
            AppMode::CamScanner,
            IconKind::Camera,
            "Cam scanner",
            "Capture pages with your camera or photos, enhance them with scanner filters, and export as PDF or images.",
            4,
        ),
        (
            AppMode::AssignmentMaker,
            IconKind::PenLine,
            "Assignment maker",
            "Turn typed text into realistic handwriting on notebook paper or your own photo, then export as PDF or images.",
            6,
        ),
    ];

    view! {
        <div class="projects-page animate-fadeIn">
            <div class="projects-layout">
                <div class="projects-main">
                    <header class="projects-main-head">
                        <div class="projects-title-row">
                            <div>
                                <h1 class="projects-title">
                                    {move || {
                                        let searching = !query.get().trim().is_empty();
                                        match view_state.get() {
                                            ProjectsView::Folder(_) if !searching => Some(view! {
                                                <button
                                                    type="button"
                                                    class="projects-back"
                                                    title="Back to all folders"
                                                    aria-label="Back to all folders"
                                                    on:click=move |_| view_state.set(ProjectsView::Home)
                                                >
                                                    <Icon kind=IconKind::ArrowLeft size=15 />
                                                </button>
                                            }),
                                            _ => None,
                                        }
                                    }}
                                    {move || {
                                        if !query.get().trim().is_empty() {
                                            "Search results".to_string()
                                        } else if let ProjectsView::Folder(fid) = view_state.get() {
                                            workspace
                                                .get()
                                                .tree
                                                .into_iter()
                                                .find_map(|n| match n {
                                                    LatexRootNode::Folder(f) if f.id == fid => Some(f.name),
                                                    _ => None,
                                                })
                                                .unwrap_or_else(|| "Your projects".to_string())
                                        } else {
                                            "Your projects".to_string()
                                        }
                                    }}
                                </h1>
                                <span class="projects-title-meta">
                                    {move || {
                                        let tree = workspace.get().tree;
                                        let folder_count = tree.iter().filter(|n| matches!(n, LatexRootNode::Folder(_))).count();
                                        let root_proj_count = tree.iter().filter(|n| matches!(n, LatexRootNode::Project(_))).count();
                                        let storage_badge = if auth.user.get().is_some() {
                                            "Cloud synced"
                                        } else {
                                            "Local device storage"
                                        };
                                        if let ProjectsView::Folder(fid) = view_state.get() {
                                            let count = tree.iter().find_map(|n| match n {
                                                LatexRootNode::Folder(f) if f.id == fid => Some(f.projects.len()),
                                                _ => None,
                                            }).unwrap_or(0);
                                            format!("{count} project{} in this folder · {storage_badge}", if count == 1 { "" } else { "s" })
                                        } else if root_proj_count > 0 {
                                            format!(
                                                "{folder_count} folder{} · {root_proj_count} unfiled project{} · {storage_badge}",
                                                if folder_count == 1 { "" } else { "s" },
                                                if root_proj_count == 1 { "" } else { "s" },
                                            )
                                        } else {
                                            format!("{folder_count} folder{} · {storage_badge}", if folder_count == 1 { "" } else { "s" })
                                        }
                                    }}
                                </span>
                            </div>
                            <button
                                type="button"
                                class=move || if search_open.get() { "projects-search-toggle active" } else { "projects-search-toggle" }
                                aria-label="Search projects"
                                on:click=move |_| {
                                    if search_open.get() {
                                        query.set(String::new());
                                        search_open.set(false);
                                    } else {
                                        search_open.set(true);
                                    }
                                }
                            >
                                <Icon kind=IconKind::Search size=18 />
                            </button>
                        </div>

                        <div class="projects-head-actions">
                            <div class=move || if search_open.get() { "projects-search open" } else { "projects-search" }>
                                <Icon kind=IconKind::Search size=14 />
                                <input
                                    type="text"
                                    prop:value=move || query.get()
                                    placeholder="Search projects…"
                                    aria-label="Search projects and folders"
                                    on:input=move |ev| query.set(event_target_value(&ev))
                                />
                            </div>
                            {move || (auth.user.get().is_some() && local_import_available.get()).then(|| view! {
                                <button
                                    type="button"
                                    class="btn quiet btn-sm"
                                    title="Move projects saved locally on this device into your signed-in cloud account"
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
                                        commit_tree(merged.tree, merged.active_file_id, HashSet::new());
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
                                class="btn secondary btn-sm"
                                on:click=move |_| open_name_dialog(NameDialogMode::NewFolder, None, "folder")
                            >
                                <Icon kind=IconKind::FolderPlus size=14 />
                                <span>"New folder"</span>
                            </button>
                            <button
                                type="button"
                                class="btn primary btn-sm"
                                on:click=move |_| {
                                    let target = match view_state.get() {
                                        ProjectsView::Folder(fid) => Some(fid),
                                        ProjectsView::Home => None,
                                    };
                                    open_name_dialog(NameDialogMode::NewProject, target, "Untitled project");
                                }
                            >
                                <Icon kind=IconKind::Plus size=14 />
                                <span>"New project"</span>
                            </button>
                        </div>
                    </header>

                    <div class="projects-list">
                        {move || {
                            let ws = workspace.get();
                            let now = now_ms();
                            let mut folders: Vec<LatexFolderNode> = ws
                                .tree
                                .iter()
                                .filter_map(|n| match n {
                                    LatexRootNode::Folder(f) => Some(f.clone()),
                                    _ => None,
                                })
                                .collect();
                            folders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

                            let root_projects: Vec<FlatProject> = ws
                                .tree
                                .iter()
                                .filter_map(|n| match n {
                                    LatexRootNode::Project(p) => Some(FlatProject {
                                        id: p.id.clone(),
                                        name: p.name.clone(),
                                        file_count: p.files.len(),
                                        updated_at: p.updated_at,
                                        folder_id: None,
                                        folder_name: None,
                                    }),
                                    _ => None,
                                })
                                .collect();

                            let mut all_projects = root_projects.clone();
                            for f in &folders {
                                for p in &f.projects {
                                    all_projects.push(FlatProject {
                                        id: p.id.clone(),
                                        name: p.name.clone(),
                                        file_count: p.files.len(),
                                        updated_at: p.updated_at,
                                        folder_id: Some(f.id.clone()),
                                        folder_name: Some(f.name.clone()),
                                    });
                                }
                            }
                            all_projects.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

                            let render_folder = |folder: LatexFolderNode| {
                                let fid_open = folder.id.clone();
                                let fid_new = folder.id.clone();
                                let fid_ren = folder.id.clone();
                                let fname_ren = folder.name.clone();
                                let fid_del = folder.id.clone();
                                let fname_del = folder.name.clone();
                                let fname_title = folder.name.clone();
                                let fname_text = folder.name;
                                let p_count = folder.projects.len();
                                view! {
                                    <div
                                        class="projects-row"
                                        role="button"
                                        tabindex="0"
                                        on:click=move |_| {
                                            view_state.set(ProjectsView::Folder(fid_open.clone()));
                                            query.set(String::new());
                                        }
                                    >
                                        <Icon kind=IconKind::Folder size=19 class="projects-row-icon folder" />
                                        <span class="projects-row-main">
                                            <span class="projects-row-name-line">
                                                <span class="projects-row-name" title=fname_title>{fname_text}</span>
                                            </span>
                                            <span class="projects-row-meta">
                                                {format!("{p_count} project{}", if p_count == 1 { "" } else { "s" })}
                                            </span>
                                        </span>
                                        <Icon kind=IconKind::ChevronRight size=16 class="projects-row-chevron" />
                                        <span class="projects-row-actions">
                                            <button
                                                type="button"
                                                class="projects-row-action"
                                                title="New project in this folder"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    open_name_dialog(NameDialogMode::NewProject, Some(fid_new.clone()), "Untitled project");
                                                }
                                            >
                                                <Icon kind=IconKind::Plus size=14 />
                                            </button>
                                            <button
                                                type="button"
                                                class="projects-row-action"
                                                title="Rename folder"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    open_name_dialog(NameDialogMode::Rename, Some(fid_ren.clone()), &fname_ren);
                                                }
                                            >
                                                <Icon kind=IconKind::Pencil size=13 />
                                            </button>
                                            <button
                                                type="button"
                                                class="projects-row-action danger"
                                                title="Delete folder"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    delete_prompt.set(Some(DeletePromptState {
                                                        is_folder: true,
                                                        id: fid_del.clone(),
                                                        label: fname_del.clone(),
                                                        extra: format!("{p_count} project{} inside will be removed too. This cannot be undone.", if p_count == 1 { "" } else { "s" }),
                                                    }));
                                                }
                                            >
                                                <Icon kind=IconKind::Trash2 size=13 />
                                            </button>
                                        </span>
                                    </div>
                                }
                            };

                            let render_project = |p: FlatProject, show_badge: bool| {
                                let pid_row = p.id.clone();
                                let pid_btn = p.id.clone();
                                let pid_ren = p.id.clone();
                                let pname_ren = p.name.clone();
                                let pid_del = p.id.clone();
                                let pname_del = p.name.clone();
                                let pname_title = p.name.clone();
                                let pname_text = p.name;
                                let f_count = p.file_count;
                                let meta = format!(
                                    "{} file{} · updated {}",
                                    f_count,
                                    if f_count == 1 { "" } else { "s" },
                                    relative_time_label(p.updated_at, now),
                                );
                                view! {
                                    <div
                                        class="projects-row"
                                        role="button"
                                        tabindex="0"
                                        on:click=move |_| on_open_project.run(pid_row.clone())
                                    >
                                        <Icon kind=IconKind::BookOpen size=17 class="projects-row-icon" />
                                        <span class="projects-row-main">
                                            <span class="projects-row-name-line">
                                                <span class="projects-row-name" title=pname_title>{pname_text}</span>
                                                {(show_badge && p.folder_name.is_some()).then(|| view! {
                                                    <span class="projects-row-path">{p.folder_name.clone().unwrap_or_default()}</span>
                                                })}
                                            </span>
                                            <span class="projects-row-meta">{meta}</span>
                                        </span>
                                        <span class="projects-row-actions">
                                            <button
                                                type="button"
                                                class="projects-row-action"
                                                title="Open project"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    on_open_project.run(pid_btn.clone());
                                                }
                                            >
                                                <Icon kind=IconKind::ArrowRight size=14 />
                                            </button>
                                            <button
                                                type="button"
                                                class="projects-row-action"
                                                title="Rename project"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    open_name_dialog(NameDialogMode::Rename, Some(pid_ren.clone()), &pname_ren);
                                                }
                                            >
                                                <Icon kind=IconKind::Pencil size=13 />
                                            </button>
                                            <button
                                                type="button"
                                                class="projects-row-action danger"
                                                title="Delete project"
                                                on:click=move |ev| {
                                                    ev.stop_propagation();
                                                    delete_prompt.set(Some(DeletePromptState {
                                                        is_folder: false,
                                                        id: pid_del.clone(),
                                                        label: pname_del.clone(),
                                                        extra: format!("{f_count} file{} inside will be removed too. This cannot be undone.", if f_count == 1 { "" } else { "s" }),
                                                    }));
                                                }
                                            >
                                                <Icon kind=IconKind::Trash2 size=13 />
                                            </button>
                                        </span>
                                    </div>
                                }
                            };

                            let q = query.get().trim().to_lowercase();
                            if !q.is_empty() {
                                let mf: Vec<LatexFolderNode> = folders
                                    .into_iter()
                                    .filter(|f| f.name.to_lowercase().contains(&q))
                                    .collect();
                                let mp: Vec<FlatProject> = all_projects
                                    .into_iter()
                                    .filter(|p| {
                                        p.name.to_lowercase().contains(&q)
                                            || p.folder_name
                                                .as_deref()
                                                .unwrap_or("")
                                                .to_lowercase()
                                                .contains(&q)
                                    })
                                    .collect();
                                if mf.is_empty() && mp.is_empty() {
                                    view! {
                                        <div class="projects-empty">
                                            <Icon kind=IconKind::Search size=28 />
                                            <h2>"No matches"</h2>
                                            <p>{format!("Nothing matches “{}”. Try a different name.", query.get().trim())}</p>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div>
                                            {(!mf.is_empty()).then(|| view! { <div class="projects-group-label">"Folders"</div> })}
                                            {mf.into_iter().map(render_folder).collect_view()}
                                            {(!mp.is_empty()).then(|| view! { <div class="projects-group-label">"Projects"</div> })}
                                            {mp.into_iter().map(|p| render_project(p, true)).collect_view()}
                                        </div>
                                    }.into_any()
                                }
                            } else if let ProjectsView::Folder(fid) = view_state.get() {
                                let fp: Vec<FlatProject> = all_projects
                                    .into_iter()
                                    .filter(|p| p.folder_id.as_deref() == Some(fid.as_str()))
                                    .collect();
                                if fp.is_empty() {
                                    let fid_btn = fid.clone();
                                    view! {
                                        <div class="projects-empty">
                                            <Icon kind=IconKind::Folder size=28 />
                                            <h2>"This folder is empty"</h2>
                                            <p>"Create a project here to start writing."</p>
                                            <button
                                                type="button"
                                                class="btn primary btn-sm"
                                                on:click=move |_| open_name_dialog(NameDialogMode::NewProject, Some(fid_btn.clone()), "Untitled project")
                                            >
                                                <Icon kind=IconKind::Plus size=14 />
                                                <span>"New project"</span>
                                            </button>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div>{fp.into_iter().map(|p| render_project(p, false)).collect_view()}</div>
                                    }.into_any()
                                }
                            } else {
                                view! {
                                    <div>
                                        {all_projects.is_empty().then(|| view! {
                                            <div class="projects-empty">
                                                <Icon kind=IconKind::Folder size=30 />
                                                <h2>"No projects yet"</h2>
                                                <p>"Create your first project to start writing in LaTeX Studio."</p>
                                                <button
                                                    type="button"
                                                    class="btn primary btn-sm"
                                                    on:click=move |_| open_name_dialog(NameDialogMode::NewProject, None, "Untitled project")
                                                >
                                                    <Icon kind=IconKind::Plus size=14 />
                                                    <span>"New project"</span>
                                                </button>
                                            </div>
                                        })}
                                        {(!folders.is_empty()).then(|| view! { <div class="projects-group-label">"Folders"</div> })}
                                        {folders.into_iter().map(render_folder).collect_view()}
                                        {(!root_projects.is_empty()).then(|| view! { <div class="projects-group-label">"Unfiled projects"</div> })}
                                        {root_projects.into_iter().map(|p| render_project(p, false)).collect_view()}
                                    </div>
                                }.into_any()
                            }
                        }}
                    </div>
                </div>
            </div>

            <section class="dashboard-cards" aria-label="Tools">
                {mode_cards.into_iter().map(|(mode, icon, title, desc, tint)| view! {
                    <button
                        type="button"
                        class="dashboard-card"
                        on:click=move |_| on_change_mode.run(mode)
                    >
                        <span class=format!("dashboard-card-icon ch-tint-{tint}")>
                            <Icon kind=icon size=20 />
                        </span>
                        <span class="dashboard-card-body">
                            <span class="dashboard-card-title">
                                {title}
                                <Icon kind=IconKind::ArrowRight size=15 />
                            </span>
                            <span class="dashboard-card-desc">{desc}</span>
                        </span>
                    </button>
                }).collect_view()}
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
                            aria-labelledby="projects-name-title"
                            on:click=move |ev| ev.stop_propagation()
                        >
                            <h2 id="projects-name-title">{title}</h2>
                            <label>
                                {label}
                                <input
                                    type="text"
                                    prop:value=move || name_input.get()
                                    on:input=move |ev| name_input.set(event_target_value(&ev))
                                    on:keydown=move |ev| {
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
