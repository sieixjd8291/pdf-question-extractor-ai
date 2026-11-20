use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const DEFAULT_BLANK_LATEX: &str = "\\documentclass[11pt]{article}\n\\usepackage[margin=1in]{geometry}\n\n\\begin{document}\n\n\\title{Untitled}\n\\author{}\n\\date{\\today}\n\\maketitle\n\n\\section{Introduction}\n\nStart writing here.\n\n\\end{document}\n";

pub const NEW_FILE_CONTENT: &str = "\\documentclass{article}\n\\begin{document}\n\n\\end{document}\n";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LatexFileNode {
    pub id: String,
    pub name: String,
    pub content: String,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LatexProjectNode {
    pub id: String,
    pub name: String,
    pub files: Vec<LatexFileNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_file_id: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LatexFolderNode {
    pub id: String,
    pub name: String,
    pub projects: Vec<LatexProjectNode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LatexRootNode {
    Project(LatexProjectNode),
    Folder(LatexFolderNode),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LatexWorkspaceState {
    pub tree: Vec<LatexRootNode>,
    pub active_file_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFileNode {
    pub id: String,
    pub name: String,
    pub updated_at: u64,
    pub size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestProjectNode {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_file_id: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    pub files: Vec<ManifestFileNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFolderNode {
    pub id: String,
    pub name: String,
    pub projects: Vec<ManifestProjectNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ManifestRootNode {
    Project(ManifestProjectNode),
    Folder(ManifestFolderNode),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudManifestDoc {
    pub owner_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    pub schema_version: u8,
    pub tree: Vec<ManifestRootNode>,
    pub active_file_id: Option<String>,
    pub tombstones: HashMap<String, u64>,
    pub project_count: usize,
    pub file_count: usize,
    pub updated_at: u64,
}

fn strip_forbidden_chars(input: &str) -> String {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

const ALLOWED_COMPANION_EXTS: &[&str] = &[".tex", ".bib", ".sty", ".cls", ".bst", ".txt"];

pub fn sanitize_file_name(input: &str) -> String {
    let normalized = input.replace('\\', "/");
    let mut segments: Vec<String> = normalized
        .split('/')
        .map(strip_forbidden_chars)
        .filter(|seg| !seg.is_empty() && seg != "." && seg != "..")
        .collect();
    let Some(last) = segments.last_mut() else {
        return String::new();
    };
    let lower = last.to_ascii_lowercase();
    if !ALLOWED_COMPANION_EXTS.iter().any(|ext| lower.ends_with(ext)) {
        last.push_str(".tex");
    }
    segments.join("/")
}

pub fn sanitize_folder_name(input: &str) -> String {
    strip_forbidden_chars(input)
}

pub fn unique_name(existing_names: &[&str], desired: &str) -> String {
    let taken: HashSet<String> = existing_names.iter().map(|s| s.to_lowercase()).collect();
    if !taken.contains(&desired.to_lowercase()) {
        return desired.to_string();
    }
    let (stem, ext) = match desired.rfind('.') {
        Some(dot) if dot > 0 => (&desired[..dot], &desired[dot..]),
        _ => (desired, ""),
    };
    for i in 2..1000 {
        let cand = format!("{stem}-{i}{ext}");
        if !taken.contains(&cand.to_lowercase()) {
            return cand;
        }
    }
    format!("{stem}-copy{ext}")
}

pub fn count_tree_stats(tree: &[LatexRootNode]) -> (usize, usize) {
    let mut projects = 0usize;
    let mut files = 0usize;
    for node in tree {
        match node {
            LatexRootNode::Project(p) => {
                projects += 1;
                files += p.files.len();
            }
            LatexRootNode::Folder(f) => {
                for p in &f.projects {
                    projects += 1;
                    files += p.files.len();
                }
            }
        }
    }
    (projects, files)
}

pub fn strip_file_contents(tree: &[LatexRootNode]) -> Vec<ManifestRootNode> {
    let map_proj = |p: &LatexProjectNode| ManifestProjectNode {
        id: p.id.clone(),
        name: p.name.clone(),
        main_file_id: p.main_file_id.clone(),
        created_at: p.created_at,
        updated_at: p.updated_at,
        files: p
            .files
            .iter()
            .map(|f| ManifestFileNode {
                id: f.id.clone(),
                name: f.name.clone(),
                updated_at: f.updated_at,
                size: f.content.len(),
            })
            .collect(),
    };
    tree.iter()
        .map(|node| match node {
            LatexRootNode::Project(p) => ManifestRootNode::Project(map_proj(p)),
            LatexRootNode::Folder(f) => ManifestRootNode::Folder(ManifestFolderNode {
                id: f.id.clone(),
                name: f.name.clone(),
                projects: f.projects.iter().map(map_proj).collect(),
            }),
        })
        .collect()
}

/// Tombstone-aware last-write-wins merge between local and cloud workspaces.
pub fn merge_workspaces(
    local: &LatexWorkspaceState,
    cloud: &LatexWorkspaceState,
    tombstones: &HashMap<String, u64>,
) -> LatexWorkspaceState {
    let is_deleted = |id: &str, updated_at: u64| -> bool {
        tombstones
            .get(id)
            .map(|&del_ts| del_ts >= updated_at)
            .unwrap_or(false)
    };

    let merge_files = |lf: &[LatexFileNode], cf: &[LatexFileNode]| -> Vec<LatexFileNode> {
        let mut by_id: HashMap<String, LatexFileNode> = HashMap::new();
        for f in cf.iter().chain(lf.iter()) {
            if is_deleted(&f.id, f.updated_at) {
                continue;
            }
            match by_id.get(&f.id) {
                Some(prev) if prev.updated_at > f.updated_at => {}
                _ => {
                    by_id.insert(f.id.clone(), f.clone());
                }
            }
        }
        let mut out: Vec<LatexFileNode> = by_id.into_values().collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    };

    let mut proj_map: HashMap<String, LatexProjectNode> = HashMap::new();
    let ingest = |tree: &[LatexRootNode], map: &mut HashMap<String, LatexProjectNode>| {
        for node in tree {
            let list: &[LatexProjectNode] = match node {
                LatexRootNode::Project(p) => std::slice::from_ref(p),
                LatexRootNode::Folder(f) => &f.projects,
            };
            for p in list {
                if is_deleted(&p.id, p.updated_at) {
                    continue;
                }
                if let Some(existing) = map.get_mut(&p.id) {
                    let merged_files = merge_files(&p.files, &existing.files);
                    if p.updated_at >= existing.updated_at {
                        existing.name = p.name.clone();
                        existing.updated_at = p.updated_at;
                        if p.main_file_id.is_some() {
                            existing.main_file_id = p.main_file_id.clone();
                        }
                    }
                    existing.main_file_id = existing
                        .main_file_id
                        .clone()
                        .filter(|mid| merged_files.iter().any(|f| f.id == *mid));
                    existing.files = merged_files;
                } else {
                    let mut clean = p.clone();
                    clean.files.retain(|f| !is_deleted(&f.id, f.updated_at));
                    clean.main_file_id = clean
                        .main_file_id
                        .filter(|mid| clean.files.iter().any(|f| f.id == *mid));
                    map.insert(p.id.clone(), clean);
                }
            }
        }
    };

    ingest(&cloud.tree, &mut proj_map);
    ingest(&local.tree, &mut proj_map);

    let mut folder_meta: HashMap<String, (String, Option<u64>, Option<u64>, Vec<String>)> =
        HashMap::new();
    let mut folder_order: Vec<String> = Vec::new();
    for node in cloud.tree.iter().chain(local.tree.iter()) {
        if let LatexRootNode::Folder(f) = node {
            if is_deleted(&f.id, f.updated_at.unwrap_or(0)) {
                continue;
            }
            match folder_meta.get_mut(&f.id) {
                Some((name, created_at, updated_at, proj_ids)) => {
                    if f.updated_at.unwrap_or(0) >= updated_at.unwrap_or(0) {
                        *name = f.name.clone();
                        *updated_at = f.updated_at;
                    }
                    if created_at.is_none() {
                        *created_at = f.created_at;
                    }
                    for fp in &f.projects {
                        if !proj_ids.contains(&fp.id) {
                            proj_ids.push(fp.id.clone());
                        }
                    }
                }
                None => {
                    folder_order.push(f.id.clone());
                    folder_meta.insert(
                        f.id.clone(),
                        (
                            f.name.clone(),
                            f.created_at,
                            f.updated_at,
                            f.projects.iter().map(|p| p.id.clone()).collect(),
                        ),
                    );
                }
            }
        }
    }

    let mut placed: HashSet<String> = HashSet::new();
    let mut emitted_folders: HashSet<String> = HashSet::new();
    let mut out_tree: Vec<LatexRootNode> = Vec::new();

    for node in cloud.tree.iter().chain(local.tree.iter()) {
        match node {
            LatexRootNode::Folder(f) => {
                if !emitted_folders.insert(f.id.clone()) {
                    continue;
                }
                let Some((name, created_at, updated_at, proj_ids)) = folder_meta.get(&f.id) else {
                    continue;
                };
                let mut folder_projs = Vec::new();
                for pid in proj_ids {
                    if !placed.contains(pid) {
                        if let Some(mp) = proj_map.get(pid) {
                            placed.insert(pid.clone());
                            folder_projs.push(mp.clone());
                        }
                    }
                }
                out_tree.push(LatexRootNode::Folder(LatexFolderNode {
                    id: f.id.clone(),
                    name: name.clone(),
                    projects: folder_projs,
                    created_at: *created_at,
                    updated_at: *updated_at,
                }));
            }
            LatexRootNode::Project(p) => {
                if !placed.contains(&p.id) {
                    if let Some(mp) = proj_map.get(&p.id) {
                        placed.insert(p.id.clone());
                        out_tree.push(LatexRootNode::Project(mp.clone()));
                    }
                }
            }
        }
    }

    let _ = folder_order;
    let active_file_id = local
        .active_file_id
        .clone()
        .filter(|id| find_file_location(&out_tree, id).is_some())
        .or_else(|| {
            cloud
                .active_file_id
                .clone()
                .filter(|id| find_file_location(&out_tree, id).is_some())
        })
        .or_else(|| first_file_id(&out_tree));
    LatexWorkspaceState {
        tree: out_tree,
        active_file_id,
    }
}

/// Normalizes a Supabase project URL (strips accidental `/rest/v1`, `/auth/v1`, or trailing `/`).
pub fn normalize_supabase_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    let lower = trimmed.to_ascii_lowercase();
    for suffix in [
        "/rest/v1",
        "/auth/v1",
        "/storage/v1",
        "/realtime/v1",
        "/functions/v1",
    ] {
        if let Some(idx) = lower.find(suffix) {
            return trimmed[..idx].trim_end_matches('/').to_string();
        }
    }
    trimmed.to_string()
}

/// Mirrors `AuthContext.tsx::describeAuthError` 1:1 in pure Rust.
pub fn describe_auth_error(raw_msg: &str) -> String {
    let lower = raw_msg.to_ascii_lowercase();
    if lower.contains("invalid login credentials") {
        "Incorrect email or password — or no account exists for this email. New here? Use Sign Up."
            .to_string()
    } else if lower.contains("email not confirmed") || lower.contains("emailnotconfirmed") {
        "This email is not verified yet. Use \"Create Account\" to receive a fresh verification code, or sign in with the OTP option.".to_string()
    } else if lower.contains("user already registered")
        || lower.contains("already been registered")
        || lower.contains("already exists")
    {
        "An account with this email already exists. Please sign in instead.".to_string()
    } else if lower.contains("signup not allowed") || lower.contains("signups not allowed") {
        "New sign-ups are currently disabled on the authentication server.".to_string()
    } else if lower.contains("rate limit") || lower.contains("too many") {
        "Too many emails or attempts right now — please wait a few minutes and try again."
            .to_string()
    } else if lower.contains("otp expired") || lower.contains("expired") {
        "The code has expired (3 minutes passed). Please request a new one.".to_string()
    } else if lower.contains("invalid otp")
        || lower.contains("invalid token")
        || lower.contains("invalid claim")
    {
        "Invalid code. Please check the 6-digit code, or request a new one.".to_string()
    } else if lower.contains("failed to fetch")
        || lower.contains("network")
        || lower.contains("fetch failed")
    {
        "Network error — check your connection (or disable your ad-blocker for this site) and try again.".to_string()
    } else if lower.contains("unsupported provider") || lower.contains("provider is not enabled") {
        "Google sign-in is not enabled yet on the authentication server.".to_string()
    } else if raw_msg.trim().is_empty() {
        "Authentication failed. Please try again.".to_string()
    } else {
        raw_msg.to_string()
    }
}

/* --------------------------------------------------------------------------
   Pure immutable workspace tree operations (shared between WASM UI & tests)
   -------------------------------------------------------------------------- */

pub fn find_project<'a>(tree: &'a [LatexRootNode], project_id: &str) -> Option<&'a LatexProjectNode> {
    for node in tree {
        match node {
            LatexRootNode::Project(p) if p.id == project_id => return Some(p),
            LatexRootNode::Folder(f) => {
                if let Some(hit) = f.projects.iter().find(|p| p.id == project_id) {
                    return Some(hit);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn find_file_location<'a>(
    tree: &'a [LatexRootNode],
    file_id: &str,
) -> Option<(&'a LatexProjectNode, &'a LatexFileNode)> {
    for node in tree {
        let projects: &[LatexProjectNode] = match node {
            LatexRootNode::Project(p) => std::slice::from_ref(p),
            LatexRootNode::Folder(f) => &f.projects,
        };
        for p in projects {
            if let Some(f) = p.files.iter().find(|f| f.id == file_id) {
                return Some((p, f));
            }
        }
    }
    None
}

pub fn first_file_id(tree: &[LatexRootNode]) -> Option<String> {
    for node in tree {
        let projects: &[LatexProjectNode] = match node {
            LatexRootNode::Project(p) => std::slice::from_ref(p),
            LatexRootNode::Folder(f) => &f.projects,
        };
        for p in projects {
            if let Some(first) = p.files.first() {
                return Some(first.id.clone());
            }
        }
    }
    None
}

pub fn collect_all_files(tree: &[LatexRootNode]) -> Vec<LatexFileNode> {
    let mut out = Vec::new();
    for node in tree {
        match node {
            LatexRootNode::Project(p) => out.extend(p.files.iter().cloned()),
            LatexRootNode::Folder(f) => {
                for p in &f.projects {
                    out.extend(p.files.iter().cloned());
                }
            }
        }
    }
    out
}

pub fn is_default_fresh_workspace(state: &LatexWorkspaceState) -> bool {
    if state.tree.len() != 1 {
        return false;
    }
    let LatexRootNode::Project(root) = &state.tree[0] else {
        return false;
    };
    if root.name != "My project" && root.name != "Untitled project" {
        return false;
    }
    if root.files.len() != 1 {
        return false;
    }
    let f = &root.files[0];
    f.name == "main.tex"
        && (f.content.trim() == DEFAULT_BLANK_LATEX.trim() || f.content.trim().is_empty())
}

pub fn fresh_workspace_with_seed(
    seed: Option<&str>,
    proj_id: String,
    file_id: String,
    now_ms: u64,
) -> LatexWorkspaceState {
    let content = match seed {
        Some(s) if !s.trim().is_empty() => s.to_string(),
        _ => DEFAULT_BLANK_LATEX.to_string(),
    };
    let project = LatexProjectNode {
        id: proj_id,
        name: "My project".to_string(),
        files: vec![LatexFileNode {
            id: file_id.clone(),
            name: "main.tex".to_string(),
            content,
            updated_at: now_ms,
        }],
        main_file_id: Some(file_id.clone()),
        created_at: now_ms,
        updated_at: now_ms,
    };
    LatexWorkspaceState {
        tree: vec![LatexRootNode::Project(project)],
        active_file_id: Some(file_id),
    }
}

pub fn add_folder(
    tree: &[LatexRootNode],
    folder_id: String,
    name: String,
    now_ms: u64,
) -> (Vec<LatexRootNode>, LatexFolderNode) {
    let folder = LatexFolderNode {
        id: folder_id,
        name,
        projects: Vec::new(),
        created_at: Some(now_ms),
        updated_at: Some(now_ms),
    };
    let mut next = tree.to_vec();
    next.push(LatexRootNode::Folder(folder.clone()));
    (next, folder)
}

pub fn add_project(
    tree: &[LatexRootNode],
    folder_id: Option<&str>,
    proj_id: String,
    file_id: String,
    name: String,
    now_ms: u64,
) -> (Vec<LatexRootNode>, LatexProjectNode) {
    let project = LatexProjectNode {
        id: proj_id,
        name,
        files: vec![LatexFileNode {
            id: file_id.clone(),
            name: "main.tex".to_string(),
            content: DEFAULT_BLANK_LATEX.to_string(),
            updated_at: now_ms,
        }],
        main_file_id: Some(file_id),
        created_at: now_ms,
        updated_at: now_ms,
    };
    let Some(fid) = folder_id else {
        let mut next = tree.to_vec();
        next.push(LatexRootNode::Project(project.clone()));
        return (next, project);
    };
    let next = tree
        .iter()
        .map(|node| match node {
            LatexRootNode::Folder(f) if f.id == fid => {
                let mut f2 = f.clone();
                f2.updated_at = Some(now_ms);
                f2.projects.push(project.clone());
                LatexRootNode::Folder(f2)
            }
            other => other.clone(),
        })
        .collect();
    (next, project)
}

pub fn add_file(
    tree: &[LatexRootNode],
    project_id: &str,
    file_id: String,
    name: String,
    content: Option<String>,
    now_ms: u64,
) -> (Vec<LatexRootNode>, LatexFileNode) {
    let file = LatexFileNode {
        id: file_id,
        name,
        content: content.unwrap_or_else(|| NEW_FILE_CONTENT.to_string()),
        updated_at: now_ms,
    };
    let next = tree
        .iter()
        .map(|node| match node {
            LatexRootNode::Project(p) if p.id == project_id => {
                let mut p2 = p.clone();
                p2.files.push(file.clone());
                p2.updated_at = now_ms;
                LatexRootNode::Project(p2)
            }
            LatexRootNode::Folder(f) => {
                let mut f2 = f.clone();
                for p in &mut f2.projects {
                    if p.id == project_id {
                        p.files.push(file.clone());
                        p.updated_at = now_ms;
                        f2.updated_at = Some(now_ms);
                    }
                }
                LatexRootNode::Folder(f2)
            }
            other => other.clone(),
        })
        .collect();
    (next, file)
}

pub fn update_file_content(
    tree: &[LatexRootNode],
    file_id: &str,
    content: String,
    now_ms: u64,
) -> Vec<LatexRootNode> {
    tree.iter()
        .map(|node| match node {
            LatexRootNode::Project(p) => {
                if !p.files.iter().any(|f| f.id == file_id) {
                    return LatexRootNode::Project(p.clone());
                }
                let mut p2 = p.clone();
                for f in &mut p2.files {
                    if f.id == file_id {
                        f.content = content.clone();
                        f.updated_at = now_ms;
                    }
                }
                p2.updated_at = now_ms;
                LatexRootNode::Project(p2)
            }
            LatexRootNode::Folder(folder) => {
                let mut f2 = folder.clone();
                let mut touched = false;
                for p in &mut f2.projects {
                    if p.files.iter().any(|f| f.id == file_id) {
                        for f in &mut p.files {
                            if f.id == file_id {
                                f.content = content.clone();
                                f.updated_at = now_ms;
                            }
                        }
                        p.updated_at = now_ms;
                        touched = true;
                    }
                }
                if touched {
                    f2.updated_at = Some(now_ms);
                }
                LatexRootNode::Folder(f2)
            }
        })
        .collect()
}

pub fn rename_tree_node(
    tree: &[LatexRootNode],
    target_id: &str,
    new_name: &str,
    now_ms: u64,
) -> Vec<LatexRootNode> {
    tree.iter()
        .map(|node| match node {
            LatexRootNode::Project(p) => {
                let mut p2 = p.clone();
                if p2.id == target_id {
                    p2.name = new_name.to_string();
                    p2.updated_at = now_ms;
                    return LatexRootNode::Project(p2);
                }
                if p2.files.iter().any(|f| f.id == target_id) {
                    for f in &mut p2.files {
                        if f.id == target_id {
                            f.name = new_name.to_string();
                            f.updated_at = now_ms;
                        }
                    }
                    p2.updated_at = now_ms;
                }
                LatexRootNode::Project(p2)
            }
            LatexRootNode::Folder(folder) => {
                let mut f2 = folder.clone();
                if f2.id == target_id {
                    f2.name = new_name.to_string();
                    f2.updated_at = Some(now_ms);
                    return LatexRootNode::Folder(f2);
                }
                let mut touched = false;
                for p in &mut f2.projects {
                    if p.id == target_id {
                        p.name = new_name.to_string();
                        p.updated_at = now_ms;
                        touched = true;
                    } else if p.files.iter().any(|f| f.id == target_id) {
                        for f in &mut p.files {
                            if f.id == target_id {
                                f.name = new_name.to_string();
                                f.updated_at = now_ms;
                            }
                        }
                        p.updated_at = now_ms;
                        touched = true;
                    }
                }
                if touched {
                    f2.updated_at = Some(now_ms);
                }
                LatexRootNode::Folder(f2)
            }
        })
        .collect()
}

pub fn remove_tree_node(
    tree: &[LatexRootNode],
    target_id: &str,
    now_ms: u64,
) -> (Vec<LatexRootNode>, HashSet<String>) {
    let mut removed_ids = HashSet::new();
    let collect_proj = |p: &LatexProjectNode, set: &mut HashSet<String>| {
        set.insert(p.id.clone());
        for f in &p.files {
            set.insert(f.id.clone());
        }
    };

    let mut next = Vec::new();
    for node in tree {
        match node {
            LatexRootNode::Project(p) => {
                if p.id == target_id {
                    collect_proj(p, &mut removed_ids);
                    continue;
                }
                let mut p2 = p.clone();
                let before = p2.files.len();
                p2.files.retain(|f| {
                    if f.id == target_id {
                        removed_ids.insert(f.id.clone());
                        false
                    } else {
                        true
                    }
                });
                if p2.files.len() != before {
                    if p2.main_file_id.as_deref() == Some(target_id) {
                        p2.main_file_id = None;
                    }
                    p2.updated_at = now_ms;
                }
                next.push(LatexRootNode::Project(p2));
            }
            LatexRootNode::Folder(folder) => {
                if folder.id == target_id {
                    removed_ids.insert(folder.id.clone());
                    for p in &folder.projects {
                        collect_proj(p, &mut removed_ids);
                    }
                    continue;
                }
                let mut f2 = folder.clone();
                let before_proj = f2.projects.len();
                f2.projects.retain(|p| {
                    if p.id == target_id {
                        collect_proj(p, &mut removed_ids);
                        false
                    } else {
                        true
                    }
                });
                let mut touched = f2.projects.len() != before_proj;
                for p in &mut f2.projects {
                    let before_f = p.files.len();
                    p.files.retain(|f| {
                        if f.id == target_id {
                            removed_ids.insert(f.id.clone());
                            false
                        } else {
                            true
                        }
                    });
                    if p.files.len() != before_f {
                        if p.main_file_id.as_deref() == Some(target_id) {
                            p.main_file_id = None;
                        }
                        p.updated_at = now_ms;
                        touched = true;
                    }
                }
                if touched {
                    f2.updated_at = Some(now_ms);
                }
                next.push(LatexRootNode::Folder(f2));
            }
        }
    }
    (next, removed_ids)
}

pub fn move_project(
    tree: &[LatexRootNode],
    project_id: &str,
    folder_id: Option<&str>,
    now_ms: u64,
) -> Vec<LatexRootNode> {
    let mut moved: Option<LatexProjectNode> = None;
    let mut without = Vec::new();
    for node in tree {
        match node {
            LatexRootNode::Project(p) if p.id == project_id => {
                moved = Some(p.clone());
            }
            LatexRootNode::Folder(f) => {
                if let Some(hit) = f.projects.iter().find(|p| p.id == project_id) {
                    moved = Some(hit.clone());
                    let mut f2 = f.clone();
                    f2.projects.retain(|p| p.id != project_id);
                    f2.updated_at = Some(now_ms);
                    without.push(LatexRootNode::Folder(f2));
                } else {
                    without.push(LatexRootNode::Folder(f.clone()));
                }
            }
            other => without.push(other.clone()),
        }
    }
    let Some(proj) = moved else {
        return tree.to_vec();
    };
    let Some(fid) = folder_id else {
        without.push(LatexRootNode::Project(proj));
        return without;
    };
    without
        .into_iter()
        .map(|node| match node {
            LatexRootNode::Folder(mut f) if f.id == fid => {
                f.projects.push(proj.clone());
                f.updated_at = Some(now_ms);
                LatexRootNode::Folder(f)
            }
            other => other,
        })
        .collect()
}

pub fn move_file(
    tree: &[LatexRootNode],
    file_id: &str,
    target_project_id: &str,
    now_ms: u64,
) -> Vec<LatexRootNode> {
    let Some((src_proj, src_file)) = find_file_location(tree, file_id) else {
        return tree.to_vec();
    };
    if src_proj.id == target_project_id {
        return tree.to_vec();
    }
    let Some(dst_proj) = find_project(tree, target_project_id) else {
        return tree.to_vec();
    };
    let existing: Vec<&str> = dst_proj.files.iter().map(|f| f.name.as_str()).collect();
    let new_name = unique_name(&existing, &src_file.name);
    let moved_file = LatexFileNode {
        id: src_file.id.clone(),
        name: new_name,
        content: src_file.content.clone(),
        updated_at: now_ms,
    };
    let (without, _) = remove_tree_node(tree, file_id, now_ms);
    without
        .into_iter()
        .map(|node| match node {
            LatexRootNode::Project(mut p) if p.id == target_project_id => {
                p.files.push(moved_file.clone());
                p.updated_at = now_ms;
                LatexRootNode::Project(p)
            }
            LatexRootNode::Folder(mut f) => {
                for p in &mut f.projects {
                    if p.id == target_project_id {
                        p.files.push(moved_file.clone());
                        p.updated_at = now_ms;
                        f.updated_at = Some(now_ms);
                    }
                }
                LatexRootNode::Folder(f)
            }
            other => other,
        })
        .collect()
}

pub fn resolve_main_file_id(project: &LatexProjectNode) -> Option<String> {
    if let Some(ref mid) = project.main_file_id {
        if project.files.iter().any(|f| f.id == *mid) {
            return Some(mid.clone());
        }
    }
    if let Some(f) = project
        .files
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case("main.tex"))
    {
        return Some(f.id.clone());
    }
    if let Some(f) = project
        .files
        .iter()
        .find(|f| f.name.to_ascii_lowercase().ends_with(".tex"))
    {
        return Some(f.id.clone());
    }
    project.files.first().map(|f| f.id.clone())
}

pub fn set_project_main_file(
    tree: &[LatexRootNode],
    project_id: &str,
    file_id: &str,
    now_ms: u64,
) -> Vec<LatexRootNode> {
    tree.iter()
        .map(|node| match node {
            LatexRootNode::Project(p) if p.id == project_id => {
                let mut p2 = p.clone();
                if p2.files.iter().any(|f| f.id == file_id) {
                    p2.main_file_id = Some(file_id.to_string());
                    p2.updated_at = now_ms;
                }
                LatexRootNode::Project(p2)
            }
            LatexRootNode::Folder(folder) => {
                let mut f2 = folder.clone();
                let mut touched = false;
                for p in &mut f2.projects {
                    if p.id == project_id && p.files.iter().any(|f| f.id == file_id) {
                        p.main_file_id = Some(file_id.to_string());
                        p.updated_at = now_ms;
                        touched = true;
                    }
                }
                if touched {
                    f2.updated_at = Some(now_ms);
                }
                LatexRootNode::Folder(f2)
            }
            other => other.clone(),
        })
        .collect()
}

pub fn rebuild_tree_from_manifest(
    manifest_tree: &[ManifestRootNode],
    contents: &HashMap<String, String>,
) -> Vec<LatexRootNode> {
    let map_proj = |p: &ManifestProjectNode| LatexProjectNode {
        id: p.id.clone(),
        name: p.name.clone(),
        main_file_id: p.main_file_id.clone(),
        created_at: p.created_at,
        updated_at: p.updated_at,
        files: p
            .files
            .iter()
            .map(|f| LatexFileNode {
                id: f.id.clone(),
                name: f.name.clone(),
                updated_at: f.updated_at,
                content: contents.get(&f.id).cloned().unwrap_or_default(),
            })
            .collect(),
    };
    manifest_tree
        .iter()
        .map(|node| match node {
            ManifestRootNode::Project(p) => LatexRootNode::Project(map_proj(p)),
            ManifestRootNode::Folder(f) => LatexRootNode::Folder(LatexFolderNode {
                id: f.id.clone(),
                name: f.name.clone(),
                projects: f.projects.iter().map(map_proj).collect(),
                created_at: None,
                updated_at: None,
            }),
        })
        .collect()
}

pub fn prune_tombstones(tombstones: &HashMap<String, u64>, now_ms: u64) -> HashMap<String, u64> {
    const TOMBSTONE_TTL_MS: u64 = 30 * 24 * 60 * 60 * 1000;
    const MAX_TOMBSTONES: usize = 500;
    let cutoff = now_ms.saturating_sub(TOMBSTONE_TTL_MS);
    let mut entries: Vec<(String, u64)> = tombstones
        .iter()
        .filter(|(_, &ts)| ts >= cutoff)
        .map(|(k, &v)| (k.clone(), v))
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    entries.truncate(MAX_TOMBSTONES);
    entries.into_iter().collect()
}

pub fn relative_time_label(ts_ms: u64, now_ms: u64) -> String {
    let diff = now_ms.saturating_sub(ts_ms);
    if diff < 60_000 {
        return "just now".to_string();
    }
    let mins = diff / 60_000;
    if mins < 60 {
        return format!("{mins} min{} ago", if mins == 1 { "" } else { "s" });
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours} hour{} ago", if hours == 1 { "" } else { "s" });
    }
    let days = hours / 24;
    format!("{days} day{} ago", if days == 1 { "" } else { "s" })
}
