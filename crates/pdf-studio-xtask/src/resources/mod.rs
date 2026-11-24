mod activity_events;
mod assignment;
mod handwriting_fonts;
mod latex_repair;
mod supabase_schema;
mod supabase_storage;
mod tailwind;
mod tailwind_input;
mod ui;

use std::{fs, path::Path};

const WEB_ROOT: &str = "crates/pdf-studio-web";
const TAILWIND_OUTPUT: &str = "styles/tailwind.css";

fn write(path: &Path, content: &str) -> Result<(), String> {
    if fs::read(path).is_ok_and(|existing| existing == content.as_bytes()) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().expect("Resource path must have a parent"))
        .and_then(|()| fs::write(path, content))
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

pub(super) fn emit_web(root: &Path) -> Result<(), String> {
    let web = root.join(WEB_ROOT);
    for (name, content) in [
        ("index.html", super::web_shell::INDEX),
        ("styles/index.css", tailwind_input::CSS),
        (TAILWIND_OUTPUT, tailwind::CSS),
        ("styles/ui.css", ui::CSS),
        ("styles/latex-repair-assistant.css", latex_repair::CSS),
        ("styles/assignment.css", assignment::CSS),
    ] {
        write(&web.join(name), content)?;
    }
    write(&root.join("public/fonts/handwriting/fonts.css"), handwriting_fonts::CSS)
}

pub(super) fn save_tailwind_snapshot(root: &Path) -> Result<(), String> {
    let path = root.join(WEB_ROOT).join(TAILWIND_OUTPUT);
    let generated = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let mut delimiter = "##".to_string();
    while generated.contains(&format!("\"{delimiter}")) {
        delimiter.push('#');
    }
    let source = format!("pub(super) const CSS: &str = r{delimiter}\"{generated}\"{delimiter};\n");
    write(&root.join("crates/pdf-studio-xtask/src/resources/tailwind.rs"), &source)
}

pub(super) fn export_sql(root: &Path) -> Result<(), String> {
    let output = root.join("target/supabase-sql");
    for (name, sql) in [
        ("supabase-schema.sql", supabase_schema::SQL),
        ("supabase-storage-schema.sql", supabase_storage::SQL),
        ("activity-events-schema.sql", activity_events::SQL),
    ] {
        write(&output.join(name), sql)?;
    }
    println!("[xtask] Exported Supabase SQL to {}", output.display());
    Ok(())
}
