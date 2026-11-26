//! Pure-Rust Archive (`.zip`, `.tar`, `.tar.gz`, `.tgz`) and Folder Importer for LaTeX Studio.
//! Zero JSZip dependency — runs identically in native Rust tests and in WASM (`pdf-studio-web`).

use crate::workspace::{
    find_project, sanitize_folder_name, unique_name, LatexFileNode, LatexFolderNode,
    LatexProjectNode, LatexRootNode,
};
use flate2::read::{DeflateDecoder, GzDecoder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedCodeFile {
    pub path: String,
    pub name: String,
    pub subpath: String,
    pub content: String,
    pub size: usize,
    pub extension: String,
    pub is_tex: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportAnalysis {
    pub files: Vec<ExtractedCodeFile>,
    pub suggested_project_name: String,
    pub has_main_tex: bool,
    pub tex_count: usize,
    pub total_count: usize,
    pub total_size: usize,
    pub top_level_folders: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportMode {
    NewProject,
    IntoActive,
    MultiProject,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationOptions {
    pub mode: ImportMode,
    pub project_name: String,
    pub target_project_id: Option<String>,
}

const CODE_EXTENSIONS: &[&str] = &[
    "tex", "latex", "ltx", "bib", "bst", "bbl", "sty", "cls", "dtx", "ins", "def", "clo", "fd",
    "txt", "md", "markdown", "rst", "org", "json", "yaml", "yml", "xml", "toml", "ini", "cfg",
    "conf", "py", "c", "cpp", "cc", "cxx", "h", "hpp", "hh", "java", "kt", "rs", "go", "js",
    "jsx", "ts", "tsx", "html", "css", "scss", "sass", "less", "r", "rmd", "m", "jl", "sh",
    "bash", "zsh", "bat", "ps1", "sql", "csv", "tsv", "toc", "aux", "out", "log",
];

const BINARY_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "ico", "webp", "pdf", "zip", "tar", "gz", "exe", "dll", "dylib",
    "so", "o", "bin", "pyc", "class", "woff", "woff2", "ttf", "eot",
];

pub fn is_ignored_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    normalized.split('/').any(|p| {
        p.starts_with('.')
            || p == "__MACOSX"
            || p == "node_modules"
            || p == "Thumbs.db"
            || p == "desktop.ini"
    })
}

pub fn is_code_or_text_file(filename: &str, content: Option<&str>) -> bool {
    if is_ignored_path(filename) {
        return false;
    }
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if BINARY_EXTENSIONS.contains(&ext.as_str()) {
        return false;
    }
    if CODE_EXTENSIONS.contains(&ext.as_str()) {
        return true;
    }
    if let Some(txt) = content {
        let sample: String = txt.chars().take(4000).collect();
        return !sample.contains('\0');
    }
    false
}

pub fn normalize_extracted_files(raw_files: Vec<ExtractedCodeFile>) -> Vec<ExtractedCodeFile> {
    let valid: Vec<ExtractedCodeFile> = raw_files
        .into_iter()
        .filter(|f| !is_ignored_path(&f.path) && !f.name.trim().is_empty())
        .collect();
    if valid.is_empty() {
        return Vec::new();
    }

    let cleaned_paths: Vec<String> = valid
        .iter()
        .map(|f| {
            f.path
                .replace('\\', "/")
                .trim_start_matches("./")
                .trim_start_matches('/')
                .to_string()
        })
        .collect();

    let split_paths: Vec<Vec<&str>> = cleaned_paths
        .iter()
        .map(|p| p.split('/').collect())
        .collect();

    let all_share_first = split_paths.iter().all(|parts| parts.len() > 1)
        && split_paths
            .first()
            .and_then(|first| first.first().copied())
            .map(|root| {
                !root.is_empty() && split_paths.iter().all(|parts| parts.first() == Some(&root))
            })
            .unwrap_or(false);

    if all_share_first {
        let root_len = split_paths[0][0].len() + 1;
        valid
            .into_iter()
            .zip(cleaned_paths)
            .map(|(mut f, clean)| {
                let sub = if clean.len() > root_len {
                    clean[root_len..].to_string()
                } else {
                    f.name.clone()
                };
                f.subpath = if sub.is_empty() { f.name.clone() } else { sub };
                f
            })
            .collect()
    } else {
        valid
            .into_iter()
            .zip(cleaned_paths)
            .map(|(mut f, clean)| {
                f.subpath = clean;
                f
            })
            .collect()
    }
}

pub fn analyze_extracted_files(
    files: Vec<ExtractedCodeFile>,
    default_name: &str,
) -> ImportAnalysis {
    let mut norm = normalize_extracted_files(files);
    for f in &mut norm {
        f.selected = true;
    }
    let tex_count = norm.iter().filter(|f| f.is_tex).count();
    let has_main_tex = norm
        .iter()
        .any(|f| f.name.eq_ignore_ascii_case("main.tex"));
    let total_size: usize = norm.iter().map(|f| f.size).sum();
    let total_count = norm.len();

    let mut folder_set = BTreeSet::new();
    for f in &norm {
        let parts: Vec<&str> = f.subpath.split('/').collect();
        if parts.len() > 1 && !parts[0].is_empty() {
            folder_set.insert(parts[0].to_string());
        }
    }

    let mut stripped = default_name.trim().to_string();
    for suffix in [".tar.gz", ".tgz", ".tar", ".zip"] {
        if stripped.to_ascii_lowercase().ends_with(suffix) {
            let new_len = stripped.len() - suffix.len();
            stripped.truncate(new_len);
            break;
        }
    }
    let suggested = {
        let clean = sanitize_folder_name(&stripped);
        if clean.is_empty() {
            "Imported Project".to_string()
        } else {
            clean
        }
    };

    ImportAnalysis {
        files: norm,
        suggested_project_name: suggested,
        has_main_tex,
        tex_count,
        total_count,
        total_size,
        top_level_folders: folder_set.into_iter().collect(),
    }
}

fn build_code_entry(raw_path: &str, raw_bytes: &[u8]) -> Option<ExtractedCodeFile> {
    let path = raw_path
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string();
    if path.is_empty() || path.ends_with('/') || is_ignored_path(&path) {
        return None;
    }
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if BINARY_EXTENSIONS.contains(&ext.as_str()) {
        return None;
    }
    let text = std::str::from_utf8(raw_bytes).ok()?.to_string();
    if !is_code_or_text_file(&path, Some(&text)) {
        return None;
    }
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let is_tex = matches!(ext.as_str(), "tex" | "latex" | "ltx");
    let size = text.len();
    Some(ExtractedCodeFile {
        subpath: path.clone(),
        path,
        name,
        content: text,
        size,
        extension: ext,
        is_tex,
        selected: true,
    })
}

pub struct RawZipEntry<'a> {
    pub name: String,
    method: u16,
    compressed: &'a [u8],
    size: u32,
}

impl RawZipEntry<'_> {
    pub fn read(&self) -> Option<Vec<u8>> {
        match self.method {
            0 if self.compressed.len() == self.size as usize => Some(self.compressed.to_vec()),
            8 => {
                let mut decoded = Vec::new();
                DeflateDecoder::new(self.compressed)
                    .take(u64::from(self.size) + 1)
                    .read_to_end(&mut decoded)
                    .ok()?;
                (decoded.len() == self.size as usize).then_some(decoded)
            }
            _ => None,
        }
    }
}

/// Indexes stored and deflated files without decompressing their payloads.
pub fn list_zip_raw_entries(bytes: &[u8]) -> Result<Vec<RawZipEntry<'_>>, String> {
    if bytes.len() < 22 {
        return Err("Invalid or truncated ZIP archive.".to_string());
    }
    // Locate End of Central Directory (EOCD) signature 0x06054b50 scanning backwards up to 65 KB.
    let min_eocd_offset = bytes.len().saturating_sub(65_557);
    let mut eocd_pos = None;
    for i in (min_eocd_offset..=bytes.len() - 22).rev() {
        if bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            eocd_pos = Some(i);
            break;
        }
    }
    let eocd = eocd_pos.ok_or_else(|| "Could not find ZIP central directory.".to_string())?;
    let total_entries = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd + 16],
        bytes[eocd + 17],
        bytes[eocd + 18],
        bytes[eocd + 19],
    ]) as usize;

    let mut raw_out = Vec::new();
    let mut directory = bytes.get(cd_offset..).unwrap_or_default();
    for _ in 0..total_entries {
        if directory.len() < 46 || directory[..4] != [0x50, 0x4b, 0x01, 0x02] {
            break;
        }
        let field_u16 = |pos: usize| u16::from_le_bytes([directory[pos], directory[pos + 1]]);
        let field_u32 = |pos: usize| u32::from_le_bytes(directory[pos..pos + 4].try_into().unwrap());
        let method = field_u16(10);
        let comp_size = field_u32(20) as usize;
        let size = field_u32(24);
        let name_end = 46 + field_u16(28) as usize;
        let next = name_end + field_u16(30) as usize + field_u16(32) as usize;
        let local_offset = field_u32(42) as usize;
        let Some(remaining) = directory.get(next..) else {
            break;
        };
        let name = String::from_utf8_lossy(&directory[46..name_end]);
        directory = remaining;

        if !matches!(method, 0 | 8) || name.ends_with('/') || is_ignored_path(&name) {
            continue;
        }
        let Some(local) = bytes.get(local_offset..) else {
            continue;
        };
        if local.len() < 30 || local[..4] != [0x50, 0x4b, 0x03, 0x04] {
            continue;
        }
        let name_len = u16::from_le_bytes([local[26], local[27]]) as usize;
        let extra_len = u16::from_le_bytes([local[28], local[29]]) as usize;
        let Some(compressed) = local
            .get(30 + name_len + extra_len..)
            .and_then(|data| data.get(..comp_size))
        else {
            continue;
        };
        raw_out.push(RawZipEntry {
            name: name.into_owned(),
            method,
            compressed,
            size,
        });
    }

    Ok(raw_out)
}

pub fn extract_zip_raw_entries(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    Ok(list_zip_raw_entries(bytes)?
        .into_iter()
        .filter_map(|entry| {
            let bytes = entry.read()?;
            Some((entry.name, bytes))
        })
        .collect())
}

/// Pure-Rust PKZIP reader supporting Stored (method 0) and Deflate (method 8) entries via Central Directory.
pub fn extract_zip_archive_bytes(bytes: &[u8]) -> Result<Vec<ExtractedCodeFile>, String> {
    let raw_entries = extract_zip_raw_entries(bytes)?;
    let mut out = Vec::new();
    for (raw_name, decoded_bytes) in raw_entries {
        if let Some(entry) = build_code_entry(&raw_name, &decoded_bytes) {
            out.push(entry);
        }
    }
    Ok(normalize_extracted_files(out))
}

/// Pure-Rust TAR / TAR.GZ / TGZ reader supporting USTAR prefixes and GNU `././@LongLink` headers.
pub fn extract_tar_archive_bytes(bytes: &[u8]) -> Result<Vec<ExtractedCodeFile>, String> {
    let raw_tar: Vec<u8> = if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut gz = GzDecoder::new(bytes);
        let mut decompressed = Vec::new();
        gz.read_to_end(&mut decompressed)
            .map_err(|e| format!("Failed to decompress gzip archive: {e}"))?;
        decompressed
    } else {
        bytes.to_vec()
    };

    let mut out = Vec::new();
    let mut offset = 0usize;
    let mut pending_long_name: Option<String> = None;

    while offset + 512 <= raw_tar.len() {
        let header = &raw_tar[offset..offset + 512];
        if header.iter().all(|&b| b == 0) {
            offset += 512;
            continue;
        }
        let read_cstr = |slice: &[u8]| -> String {
            let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
            String::from_utf8_lossy(&slice[..end]).trim().to_string()
        };

        let mut name = read_cstr(&header[0..100]);
        let size_octal = read_cstr(&header[124..136]);
        let size = usize::from_str_radix(size_octal.trim(), 8).unwrap_or(0);
        let typeflag = header[156];
        let prefix = read_cstr(&header[345..500]);
        if !prefix.is_empty() {
            name = format!("{prefix}/{name}");
        }
        if let Some(long_name) = pending_long_name.take() {
            name = long_name;
        }

        let data_start = offset + 512;
        let padded_blocks = ((size + 511) / 512) * 512;
        if data_start + size > raw_tar.len() {
            break;
        }

        if typeflag == b'L' {
            pending_long_name = Some(read_cstr(&raw_tar[data_start..data_start + size]));
        } else if (typeflag == 0 || typeflag == b'0' || typeflag == b' ')
            && !name.ends_with('/')
            && !is_ignored_path(&name)
        {
            if let Some(entry) = build_code_entry(&name, &raw_tar[data_start..data_start + size]) {
                out.push(entry);
            }
        }

        offset = data_start + padded_blocks;
    }

    Ok(normalize_extracted_files(out))
}

fn flatten_subpath_for_project(subpath: &str) -> String {
    let clean = subpath
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string();
    let parts: Vec<&str> = clean.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 1 {
        return parts.first().copied().unwrap_or("untitled.tex").to_string();
    }
    parts.join("_")
}

/// Integrates selected extracted code files into the LaTeX workspace tree.
/// Returns `(updated_tree, first_created_or_updated_file_id, target_project_id)`.
pub fn integrate_imported_files<F>(
    tree: &[LatexRootNode],
    files: &[ExtractedCodeFile],
    options: &IntegrationOptions,
    now_ms: u64,
    mut next_uid: F,
) -> (Vec<LatexRootNode>, Option<String>, Option<String>)
where
    F: FnMut(&str) -> String,
{
    let selected: Vec<&ExtractedCodeFile> = files.iter().filter(|f| f.selected).collect();
    if selected.is_empty() {
        return (tree.to_vec(), None, None);
    }

    match options.mode {
        ImportMode::IntoActive => {
            if let Some(ref target_id) = options.target_project_id {
                if find_project(tree, target_id).is_some() {
                    let mut first_id = None;
                    let next_tree = tree
                        .iter()
                        .map(|node| match node {
                            LatexRootNode::Project(p) if p.id == *target_id => {
                                let mut p2 = p.clone();
                                for ef in &selected {
                                    let existing_names: Vec<&str> =
                                        p2.files.iter().map(|f| f.name.as_str()).collect();
                                    let desired = flatten_subpath_for_project(&ef.subpath);
                                    let fname = unique_name(&existing_names, &desired);
                                    let fid = next_uid("file");
                                    if first_id.is_none() || ef.name.eq_ignore_ascii_case("main.tex")
                                    {
                                        first_id = Some(fid.clone());
                                    }
                                    p2.files.push(LatexFileNode {
                                        id: fid,
                                        name: fname,
                                        content: ef.content.clone(),
                                        updated_at: now_ms,
                                    });
                                }
                                p2.updated_at = now_ms;
                                LatexRootNode::Project(p2)
                            }
                            LatexRootNode::Folder(folder) => {
                                let mut f2 = folder.clone();
                                for p in &mut f2.projects {
                                    if p.id == *target_id {
                                        for ef in &selected {
                                            let existing_names: Vec<&str> =
                                                p.files.iter().map(|f| f.name.as_str()).collect();
                                            let desired = flatten_subpath_for_project(&ef.subpath);
                                            let fname = unique_name(&existing_names, &desired);
                                            let fid = next_uid("file");
                                            if first_id.is_none()
                                                || ef.name.eq_ignore_ascii_case("main.tex")
                                            {
                                                first_id = Some(fid.clone());
                                            }
                                            p.files.push(LatexFileNode {
                                                id: fid,
                                                name: fname,
                                                content: ef.content.clone(),
                                                updated_at: now_ms,
                                            });
                                        }
                                        p.updated_at = now_ms;
                                        f2.updated_at = Some(now_ms);
                                    }
                                }
                                LatexRootNode::Folder(f2)
                            }
                            other => other.clone(),
                        })
                        .collect();
                    return (next_tree, first_id, Some(target_id.clone()));
                }
            }
            // Fallback to NewProject if active project is missing
            let fallback = IntegrationOptions {
                mode: ImportMode::NewProject,
                project_name: options.project_name.clone(),
                target_project_id: None,
            };
            integrate_imported_files(tree, files, &fallback, now_ms, next_uid)
        }
        ImportMode::NewProject => {
            let root_proj_names: Vec<&str> = tree
                .iter()
                .filter_map(|n| match n {
                    LatexRootNode::Project(p) => Some(p.name.as_str()),
                    _ => None,
                })
                .collect();
            let base = sanitize_folder_name(&options.project_name);
            let proj_name = unique_name(
                &root_proj_names,
                if base.is_empty() {
                    "Imported Project"
                } else {
                    &base
                },
            );
            let proj_id = next_uid("proj");
            let mut proj_files: Vec<LatexFileNode> = Vec::new();
            let mut main_file_id: Option<String> = None;

            for ef in &selected {
                let existing: Vec<&str> = proj_files.iter().map(|f| f.name.as_str()).collect();
                let desired = flatten_subpath_for_project(&ef.subpath);
                let fname = unique_name(&existing, &desired);
                let fid = next_uid("file");
                if main_file_id.is_none() || ef.name.eq_ignore_ascii_case("main.tex") {
                    main_file_id = Some(fid.clone());
                }
                proj_files.push(LatexFileNode {
                    id: fid,
                    name: fname,
                    content: ef.content.clone(),
                    updated_at: now_ms,
                });
            }

            let mut next = tree.to_vec();
            next.push(LatexRootNode::Project(LatexProjectNode {
                id: proj_id.clone(),
                name: proj_name,
                files: proj_files,
                main_file_id: main_file_id.clone(),
                created_at: now_ms,
                updated_at: now_ms,
            }));
            (next, main_file_id, Some(proj_id))
        }
        ImportMode::MultiProject => {
            let folder_names: Vec<&str> = tree
                .iter()
                .filter_map(|n| match n {
                    LatexRootNode::Folder(f) => Some(f.name.as_str()),
                    _ => None,
                })
                .collect();
            let base_folder = sanitize_folder_name(&options.project_name);
            let folder_name = unique_name(
                &folder_names,
                if base_folder.is_empty() {
                    "Imported Workspace"
                } else {
                    &base_folder
                },
            );
            let folder_id = next_uid("dir");

            let mut grouped: BTreeMap<String, Vec<&ExtractedCodeFile>> = BTreeMap::new();
            for ef in &selected {
                let parts: Vec<&str> = ef.subpath.split('/').collect();
                let group = if parts.len() > 1 && !parts[0].is_empty() {
                    parts[0].to_string()
                } else {
                    "Root Files".to_string()
                };
                grouped.entry(group).or_default().push(*ef);
            }

            let mut projects = Vec::new();
            let mut first_file_id = None;
            let mut first_proj_id = None;

            for (group_name, group_files) in grouped {
                let pid = next_uid("proj");
                if first_proj_id.is_none() {
                    first_proj_id = Some(pid.clone());
                }
                let mut p_files: Vec<LatexFileNode> = Vec::new();
                for ef in group_files {
                    let existing: Vec<&str> = p_files.iter().map(|f| f.name.as_str()).collect();
                    let sub_without_group = ef
                        .subpath
                        .strip_prefix(&format!("{group_name}/"))
                        .unwrap_or(&ef.name);
                    let desired = flatten_subpath_for_project(sub_without_group);
                    let fname = unique_name(&existing, &desired);
                    let fid = next_uid("file");
                    if first_file_id.is_none() {
                        first_file_id = Some(fid.clone());
                    }
                    p_files.push(LatexFileNode {
                        id: fid,
                        name: fname,
                        content: ef.content.clone(),
                        updated_at: now_ms,
                    });
                }
                projects.push(LatexProjectNode {
                    id: pid,
                    name: sanitize_folder_name(&group_name),
                    files: p_files,
                    main_file_id: None,
                    created_at: now_ms,
                    updated_at: now_ms,
                });
            }

            let mut next = tree.to_vec();
            next.push(LatexRootNode::Folder(LatexFolderNode {
                id: folder_id,
                name: folder_name,
                projects,
                created_at: Some(now_ms),
                updated_at: Some(now_ms),
            }));
            (next, first_file_id, first_proj_id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_entry_reads_stored_and_deflated_payloads() {
        use std::io::Write;

        let data = b"page contents";
        let stored = RawZipEntry {
            name: "page.jpg".into(),
            method: 0,
            compressed: data,
            size: data.len() as u32,
        };
        assert_eq!(stored.read().as_deref(), Some(data.as_slice()));

        let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(data).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut deflated = RawZipEntry { method: 8, compressed: &compressed, ..stored };
        assert_eq!(deflated.read().as_deref(), Some(data.as_slice()));
        deflated.size -= 1;
        assert!(deflated.read().is_none());
    }

    #[test]
    fn analyzes_and_integrates_extracted_files_into_multi_project_folder() {
        let raw = vec![
            ExtractedCodeFile {
                path: "coursework/hw1/main.tex".into(),
                name: "main.tex".into(),
                subpath: "coursework/hw1/main.tex".into(),
                content: "\\documentclass{article}\\begin{document}HW1\\end{document}".into(),
                size: 55,
                extension: "tex".into(),
                is_tex: true,
                selected: true,
            },
            ExtractedCodeFile {
                path: "coursework/hw2/main.tex".into(),
                name: "main.tex".into(),
                subpath: "coursework/hw2/main.tex".into(),
                content: "\\documentclass{article}\\begin{document}HW2\\end{document}".into(),
                size: 55,
                extension: "tex".into(),
                is_tex: true,
                selected: true,
            },
        ];

        let analysis = analyze_extracted_files(raw, "coursework.tar.gz");
        assert_eq!(analysis.suggested_project_name, "coursework");
        assert_eq!(analysis.top_level_folders, vec!["hw1", "hw2"]);
        assert!(analysis.has_main_tex);

        let mut seq = 0u32;
        let (tree, first_file, first_proj) = integrate_imported_files(
            &[],
            &analysis.files,
            &IntegrationOptions {
                mode: ImportMode::MultiProject,
                project_name: analysis.suggested_project_name,
                target_project_id: None,
            },
            1_700_000_000_000,
            |prefix| {
                seq += 1;
                format!("{prefix}_{seq}")
            },
        );
        assert!(first_file.is_some());
        assert!(first_proj.is_some());
        assert_eq!(tree.len(), 1);
        match &tree[0] {
            LatexRootNode::Folder(f) => {
                assert_eq!(f.name, "coursework");
                assert_eq!(f.projects.len(), 2);
            }
            _ => panic!("expected folder"),
        }
    }
}
