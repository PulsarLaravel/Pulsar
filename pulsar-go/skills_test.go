package panel

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

const agentsWithSkillsList = "# App\n\n## Skills\n\n- `writing-laravel-go-apps` — Writing app code.\n\n## Notes\n\nNothing.\n"

func TestSkillGuideTableNamesRealDocs(t *testing.T) {
	content, err := skillFiles.ReadFile(skillRoot + "/SKILL.md")
	if err != nil {
		t.Fatal(err)
	}

	guide := regexp.MustCompile("`(?:<docs>/)?([a-z-]+\\.md)`")
	matches := guide.FindAllStringSubmatch(string(content), -1)
	if len(matches) == 0 {
		t.Fatal("SKILL.md names no guides")
	}
	for _, match := range matches {
		if _, err := os.Stat(filepath.Join("docs", match[1])); err != nil {
			t.Errorf("SKILL.md names %s, which is not in docs/: %v", match[1], err)
		}
	}
}

func TestSkillsCommandWritesSkillAndAgentsLine(t *testing.T) {
	app := t.TempDir()
	writeFile(t, filepath.Join(app, "AGENTS.md"), agentsWithSkillsList)

	dir, err := InstallSkills(app)
	if err != nil {
		t.Fatal(err)
	}

	if _, err := os.Stat(filepath.Join(dir, "SKILL.md")); err != nil {
		t.Fatalf("SKILL.md not written: %v", err)
	}
	info, err := os.Stat(filepath.Join(dir, "scripts", "docs-path.sh"))
	if err != nil {
		t.Fatalf("docs-path.sh not written: %v", err)
	}
	if info.Mode()&0o111 == 0 {
		t.Fatalf("docs-path.sh mode %v is not executable", info.Mode())
	}

	agents := readFile(t, filepath.Join(app, "AGENTS.md"))
	if strings.Count(agents, skillLine) != 1 {
		t.Fatalf("AGENTS.md has the skill line %d times, want once:\n%s", strings.Count(agents, skillLine), agents)
	}
	if strings.Index(agents, skillLine) > strings.Index(agents, "## Notes") {
		t.Fatalf("skill line landed outside the Skills section:\n%s", agents)
	}
}

func TestSkillsCommandIsIdempotent(t *testing.T) {
	app := t.TempDir()
	writeFile(t, filepath.Join(app, "AGENTS.md"), agentsWithSkillsList)

	for range 2 {
		if _, err := InstallSkills(app); err != nil {
			t.Fatal(err)
		}
	}

	agents := readFile(t, filepath.Join(app, "AGENTS.md"))
	if strings.Count(agents, skillLine) != 1 {
		t.Fatalf("after two runs AGENTS.md has the skill line %d times", strings.Count(agents, skillLine))
	}

	embedded, err := skillFiles.ReadFile(skillRoot + "/SKILL.md")
	if err != nil {
		t.Fatal(err)
	}
	if got := readFile(t, filepath.Join(app, ".agents", "skills", skillName, "SKILL.md")); got != string(embedded) {
		t.Fatal("installed SKILL.md differs from the embedded copy")
	}
}

func writeFile(t *testing.T, path, content string) {
	t.Helper()
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

func readFile(t *testing.T, path string) string {
	t.Helper()
	content, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}

	return string(content)
}
