use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use panel::skills::{SKILL, SKILL_LINE, install};

fn scratch_app(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("panel-skills-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the scratch app directory is created");
    fs::write(
        dir.join("AGENTS.md"),
        "# App\n\n## Skills\n\n- `writing-laravel-rust-apps` — Writing app code.\n\n## Notes\n\nNothing.\n",
    )
    .expect("AGENTS.md is written");

    dir
}

fn pulsar_docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pulsar-rust/docs")
}

#[test]
fn skill_guide_table_names_real_docs() {
    let docs = pulsar_docs();
    let guides: Vec<&str> = SKILL
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|token| token.ends_with(".md"))
        .map(|token| token.trim_start_matches("<docs>/"))
        .collect();

    assert!(!guides.is_empty(), "SKILL.md names no guides");
    for guide in guides {
        assert!(
            docs.join(guide).is_file(),
            "SKILL.md names {guide}, which is not in pulsar-rust/docs/"
        );
    }
}

#[test]
fn skills_command_writes_skill_and_agents_line() {
    let app = scratch_app("writes");

    let dir = install(&app).expect("the skill installs");

    assert_eq!(fs::read_to_string(dir.join("SKILL.md")).unwrap(), SKILL);
    let mode = fs::metadata(dir.join("scripts").join("docs-path.mjs"))
        .unwrap()
        .permissions();
    assert_ne!(
        std::os::unix::fs::PermissionsExt::mode(&mode) & 0o111,
        0,
        "docs-path.mjs is executable"
    );

    let agents = fs::read_to_string(app.join("AGENTS.md")).unwrap();
    assert_eq!(agents.matches(SKILL_LINE).count(), 1);
    assert!(
        agents.find(SKILL_LINE) < agents.find("## Notes"),
        "the line lands inside the Skills section"
    );
}

#[test]
fn skills_command_is_idempotent() {
    let app = scratch_app("idempotent");

    install(&app).expect("the first run installs");
    let dir = install(&app).expect("the second run installs");

    let agents = fs::read_to_string(app.join("AGENTS.md")).unwrap();
    assert_eq!(agents.matches(SKILL_LINE).count(), 1);
    assert_eq!(fs::read_to_string(dir.join("SKILL.md")).unwrap(), SKILL);
}

#[test]
fn docs_path_script_finds_the_installed_docs() {
    let app = scratch_app("docs-path");
    let dir = install(&app).expect("the skill installs");

    let output = Command::new("node")
        .arg(dir.join("scripts").join("docs-path.mjs"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("node runs the script");

    assert!(
        output.status.success(),
        "docs-path.mjs failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
    assert!(printed.join("installation.md").is_file());
}
