use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use laravel::console::{Console, command};

pub const SKILL_NAME: &str = "building-pulsar-panels";

pub const SKILL_LINE: &str = "- `building-pulsar-panels` — Building Pulsar admin panels: resources, fields, policies, login.";

pub const SKILL: &str = include_str!("../skills/building-pulsar-panels/SKILL.md");

pub const DOCS_PATH: &str = include_str!("../skills/building-pulsar-panels/scripts/docs-path.mjs");

/// Install the Pulsar agent skill into this application.
#[command("panel:skills")]
pub async fn install_skills(console: &mut Console) -> laravel::Result<()> {
    let root = std::env::current_dir()?;
    let dir = install(&root)?;

    console.success(format!(
        "Installed the {SKILL_NAME} skill in {}.",
        dir.display()
    ));

    Ok(())
}

pub fn install(root: &Path) -> io::Result<PathBuf> {
    let dir = root.join(".agents").join("skills").join(SKILL_NAME);
    write_file(&dir.join("SKILL.md"), SKILL, 0o644)?;
    write_file(&dir.join("scripts").join("docs-path.mjs"), DOCS_PATH, 0o755)?;
    add_skill_line(&root.join("AGENTS.md"))?;

    Ok(dir)
}

fn write_file(path: &Path, content: &str, mode: u32) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)?;

    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

fn add_skill_line(path: &Path) -> io::Result<()> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };

    fs::write(path, agents_with_skill(&content))
}

fn agents_with_skill(content: &str) -> String {
    if content.contains(SKILL_LINE) {
        return content.to_owned();
    }

    let trimmed = content.trim_end_matches('\n');
    let mut lines: Vec<String> = if trimmed.is_empty() {
        Vec::new()
    } else {
        trimmed.split('\n').map(str::to_owned).collect()
    };

    let Some(start) = lines.iter().position(|line| line == "## Skills") else {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.extend(["## Skills".to_owned(), String::new(), SKILL_LINE.to_owned()]);

        return format!("{}\n", lines.join("\n"));
    };

    let end = lines[start + 1..]
        .iter()
        .position(|line| line.starts_with("## "))
        .map_or(lines.len(), |offset| start + 1 + offset);

    let mut at = end;
    while at > start + 1 && lines[at - 1].trim().is_empty() {
        at -= 1;
    }
    lines.insert(at, SKILL_LINE.to_owned());

    format!("{}\n", lines.join("\n"))
}
