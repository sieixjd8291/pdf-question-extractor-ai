//! Shared LaTeX workspace mutations, local/cloud persistence, and ZIP export
//! used across the Projects Hub and LaTeX Studio editor.

use crate::pdf_interop::{download_bytes, sanitize_export_stem};
use crate::storage::{next_uid, now_ms, save_local_workspace};
use crate::supabase::{bump_workspace_revision, enqueue_cloud_save, write_cloud_cache, AppUser};
use leptos::prelude::*;
use pdf_studio_core::workspace::{
    add_file, add_folder, add_project, find_file_location, find_project, first_file_id,
    move_project, remove_tree_node, rename_tree_node, resolve_main_file_id, sanitize_file_name,
    sanitize_folder_name, set_project_main_file, unique_name, LatexFileNode, LatexFolderNode,
    LatexProjectNode, LatexRootNode, LatexWorkspaceState,
};
use pdf_studio_export::zip_writer::ZipBuilder;
use std::collections::HashSet;

/// Finds a project and its enclosing folder (if any) in the workspace tree.
pub fn find_project_with_folder<'a>(
    tree: &'a [LatexRootNode],
    project_id: &str,
) -> Option<(Option<&'a LatexFolderNode>, &'a LatexProjectNode)> {
    for node in tree {
        match node {
            LatexRootNode::Project(p) if p.id == project_id => return Some((None, p)),
            LatexRootNode::Folder(f) => {
                if let Some(p) = f.projects.iter().find(|p| p.id == project_id) {
                    return Some((Some(f), p));
                }
            }
            _ => {}
        }
    }
    None
}

/// Commits an updated workspace tree to reactive state and persists to either
/// Supabase cloud storage (when signed in) or browser localStorage (when signed out).
pub fn commit_workspace(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    next_tree: Vec<LatexRootNode>,
    next_active: Option<String>,
    deleted_ids: HashSet<String>,
) -> LatexWorkspaceState {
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

    bump_workspace_revision();
    workspace.set(updated_ws.clone());

    if let Some(u) = user {
        write_cloud_cache(&u.uid, &updated_ws);
        enqueue_cloud_save(u.uid, u.email, updated_ws.clone(), deleted_ids, |_| {});
    } else {
        save_local_workspace(&updated_ws);
    }

    updated_ws
}

pub fn create_folder_in_workspace(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    raw_name: &str,
) -> Option<LatexFolderNode> {
    let clean = sanitize_folder_name(raw_name);
    let desired = if clean.is_empty() { "folder" } else { &clean };
    let tree = workspace.get_untracked().tree;
    let existing: Vec<&str> = tree
        .iter()
        .filter_map(|n| match n {
            LatexRootNode::Folder(f) => Some(f.name.as_str()),
            _ => None,
        })
        .collect();
    let name = unique_name(&existing, desired);
    let (next_tree, folder) = add_folder(&tree, next_uid("dir"), name, now_ms());
    commit_workspace(workspace, user, next_tree, None, HashSet::new());
    Some(folder)
}

pub fn create_project_in_workspace(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    folder_id: Option<&str>,
    raw_name: &str,
) -> Option<LatexProjectNode> {
    let clean = sanitize_folder_name(raw_name);
    let desired = if clean.is_empty() {
        "Untitled project"
    } else {
        &clean
    };
    let tree = workspace.get_untracked().tree;
    let existing: Vec<&str> = if let Some(fid) = folder_id {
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
    let name = unique_name(&existing, desired);
    let (next_tree, proj) = add_project(
        &tree,
        folder_id,
        next_uid("proj"),
        next_uid("file"),
        name,
        now_ms(),
    );
    let first_fid = resolve_main_file_id(&proj);
    commit_workspace(workspace, user, next_tree, first_fid, HashSet::new());
    Some(proj)
}

pub fn rename_node_in_workspace(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    target_id: &str,
    raw_name: &str,
    is_file: bool,
) -> Option<String> {
    let clean = if is_file {
        sanitize_file_name(raw_name)
    } else {
        sanitize_folder_name(raw_name)
    };
    if clean.is_empty() {
        return None;
    }
    let tree = workspace.get_untracked().tree;
    let next_tree = rename_tree_node(&tree, target_id, &clean, now_ms());
    commit_workspace(workspace, user, next_tree, None, HashSet::new());
    Some(clean)
}

pub fn delete_node_in_workspace(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    target_id: &str,
) -> HashSet<String> {
    let tree = workspace.get_untracked().tree;
    let (next_tree, removed_ids) = remove_tree_node(&tree, target_id, now_ms());
    commit_workspace(workspace, user, next_tree, None, removed_ids.clone());
    removed_ids
}

pub fn move_project_in_workspace(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    project_id: &str,
    target_folder_id: Option<&str>,
) {
    let tree = workspace.get_untracked().tree;
    let next_tree = move_project(&tree, project_id, target_folder_id, now_ms());
    commit_workspace(workspace, user, next_tree, None, HashSet::new());
}

pub fn create_file_in_project(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    project_id: &str,
    raw_name: &str,
    content: Option<String>,
) -> Option<LatexFileNode> {
    let clean = sanitize_file_name(raw_name);
    if clean.is_empty() {
        return None;
    }
    let tree = workspace.get_untracked().tree;
    let proj = find_project(&tree, project_id)?;
    let existing: Vec<&str> = proj.files.iter().map(|f| f.name.as_str()).collect();
    let name = unique_name(&existing, &clean);
    let (next_tree, file) = add_file(&tree, project_id, next_uid("file"), name, content, now_ms());
    commit_workspace(
        workspace,
        user,
        next_tree,
        Some(file.id.clone()),
        HashSet::new(),
    );
    Some(file)
}

pub fn duplicate_file_in_project(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    project_id: &str,
    source_file_id: &str,
) -> Option<LatexFileNode> {
    let tree = workspace.get_untracked().tree;
    let proj = find_project(&tree, project_id)?;
    let src = proj.files.iter().find(|f| f.id == source_file_id)?;
    let existing: Vec<&str> = proj.files.iter().map(|f| f.name.as_str()).collect();
    let name = unique_name(&existing, &src.name);
    let (next_tree, file) = add_file(
        &tree,
        project_id,
        next_uid("file"),
        name,
        Some(src.content.clone()),
        now_ms(),
    );
    commit_workspace(
        workspace,
        user,
        next_tree,
        Some(file.id.clone()),
        HashSet::new(),
    );
    Some(file)
}

pub fn set_main_file_in_project(
    workspace: RwSignal<LatexWorkspaceState>,
    user: Option<AppUser>,
    project_id: &str,
    file_id: &str,
) {
    let tree = workspace.get_untracked().tree;
    let next_tree = set_project_main_file(&tree, project_id, file_id, now_ms());
    commit_workspace(workspace, user, next_tree, None, HashSet::new());
}

/// Packages all files in a project into a `.zip` archive and triggers a browser download.
pub fn export_project_zip(project: &LatexProjectNode) -> Result<String, String> {
    let mut zip = ZipBuilder::new();
    for file in &project.files {
        let entry_path = file.name.trim_start_matches('/');
        if !entry_path.is_empty() {
            zip.add_file(entry_path, file.content.as_bytes().to_vec());
        }
    }
    let bytes = zip.finish();
    let stem = sanitize_export_stem(&project.name);
    let filename = format!("{stem}.zip");
    download_bytes(&bytes, "application/zip", &filename)?;
    Ok(filename)
}
