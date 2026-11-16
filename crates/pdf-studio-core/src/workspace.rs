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

pub fn sanitize_file_name(input: &str) -> String {
    let base = strip_forbidden_chars(input);
    if base.is_empty() {
        return String::new();
    }
    if base.to_ascii_lowercase().ends_with(".tex") {
        base
    } else {
        format!("{base}.tex")
    }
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
                    }
                    existing.files = merged_files;
                } else {
                    let mut clean = p.clone();
                    clean.files.retain(|f| !is_deleted(&f.id, f.updated_at));
                    map.insert(p.id.clone(), clean);
                }
            }
        }
    };

    ingest(&cloud.tree, &mut proj_map);
    ingest(&local.tree, &mut proj_map);

    let mut placed: HashSet<String> = HashSet::new();
    let mut out_tree: Vec<LatexRootNode> = Vec::new();

    for node in cloud.tree.iter().chain(local.tree.iter()) {
        match node {
            LatexRootNode::Folder(f) => {
                if out_tree
                    .iter()
                    .any(|n| matches!(n, LatexRootNode::Folder(ef) if ef.id == f.id))
                {
                    continue;
                }
                let mut folder_projs = Vec::new();
                for fp in &f.projects {
                    if !placed.contains(&fp.id) {
                        if let Some(mp) = proj_map.get(&fp.id) {
                            placed.insert(fp.id.clone());
                            folder_projs.push(mp.clone());
                        }
                    }
                }
                out_tree.push(LatexRootNode::Folder(LatexFolderNode {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    projects: folder_projs,
                    created_at: f.created_at,
                    updated_at: f.updated_at,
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

    let active_file_id = local
        .active_file_id
        .clone()
        .or_else(|| cloud.active_file_id.clone());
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
