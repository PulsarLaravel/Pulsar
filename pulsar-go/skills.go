package panel

import (
	"context"
	"embed"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"go.laravel.com/console"
)

const skillName = "building-pulsar-panels"

const skillLine = "- `building-pulsar-panels` — Building Pulsar admin panels: resources, fields, policies, login."

const skillRoot = "skills/" + skillName

//go:embed skills/building-pulsar-panels
var skillFiles embed.FS

type SkillsCommand struct{}

func (*SkillsCommand) Name() string { return "panel:skills" }

func (*SkillsCommand) Description() string {
	return "Install the Pulsar agent skill into this application"
}

func (*SkillsCommand) Run(_ context.Context, c *console.Console) error {
	root, err := os.Getwd()
	if err != nil {
		return err
	}
	dir, err := InstallSkills(root)
	if err != nil {
		return err
	}
	c.Successf("Installed the %s skill in %s.", skillName, dir)

	return nil
}

func InstallSkills(root string) (string, error) {
	dir := filepath.Join(root, ".agents", "skills", skillName)
	if err := copySkill(dir); err != nil {
		return "", err
	}
	if err := addSkillLine(filepath.Join(root, "AGENTS.md")); err != nil {
		return "", err
	}

	return dir, nil
}

func copySkill(dir string) error {
	return fs.WalkDir(skillFiles, skillRoot, func(path string, entry fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		target := filepath.Join(dir, strings.TrimPrefix(path, skillRoot))
		if entry.IsDir() {
			return os.MkdirAll(target, 0o755)
		}
		content, err := skillFiles.ReadFile(path)
		if err != nil {
			return err
		}
		if err := os.MkdirAll(filepath.Dir(target), 0o755); err != nil {
			return err
		}
		if err := os.WriteFile(target, content, 0o644); err != nil {
			return err
		}

		return os.Chmod(target, skillMode(path))
	})
}

func skillMode(path string) fs.FileMode {
	if filepath.Ext(path) == ".sh" {
		return 0o755
	}

	return 0o644
}

func addSkillLine(path string) error {
	content, err := os.ReadFile(path)
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}

	return os.WriteFile(path, []byte(agentsWithSkill(string(content))), 0o644)
}

func agentsWithSkill(content string) string {
	if strings.Contains(content, skillLine) {
		return content
	}

	var lines []string
	if trimmed := strings.TrimRight(content, "\n"); trimmed != "" {
		lines = strings.Split(trimmed, "\n")
	}

	start := slices.Index(lines, "## Skills")
	if start < 0 {
		if len(lines) > 0 {
			lines = append(lines, "")
		}
		lines = append(lines, "## Skills", "", skillLine)

		return strings.Join(lines, "\n") + "\n"
	}

	end := len(lines)
	for i := start + 1; i < len(lines); i++ {
		if strings.HasPrefix(lines[i], "## ") {
			end = i
			break
		}
	}

	at := end
	for at > start+1 && strings.TrimSpace(lines[at-1]) == "" {
		at--
	}
	lines = slices.Insert(lines, at, skillLine)

	return strings.Join(lines, "\n") + "\n"
}
