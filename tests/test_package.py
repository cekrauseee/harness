"""Check that a checkout exposes a consistent installable plugin."""

import json
import os
import re
import subprocess
import sys
import tomllib
import unittest
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]


class Package(unittest.TestCase):
    def test_manifests_reference_the_distributed_package(self):
        plugin = json.loads((ROOT / "plugin.json").read_text())
        claude = json.loads((ROOT / ".claude-plugin/plugin.json").read_text())
        project = tomllib.loads((ROOT / "pyproject.toml").read_text())["project"]
        version = subprocess.check_output(
            [ROOT / "bin/harness", "--version"],
            text=True,
            env=dict(os.environ, HARNESS_PYTHON=sys.executable),
        ).strip()
        self.assertEqual(version, project["version"])
        for manifest in (plugin, claude):
            self.assertEqual(manifest["name"], "harness")
            self.assertEqual(manifest["version"], version)
        onboarding = ROOT / plugin["extensions"]["com.openai"]["onboardingSkill"]
        self.assertIn(onboarding, (ROOT / claude["skills"]).glob("*/SKILL.md"))
        hooks = json.loads((ROOT / claude["hooks"]).read_text())["hooks"]
        for event in ("SessionStart", "PostToolUse", "PostToolUseFailure"):
            self.assertTrue(hooks[event])

    def test_local_skill_references_resolve_inside_plugin(self):
        for document in (ROOT / "skills").rglob("*.md"):
            for target in re.findall(r"\]\(([^)]+)\)", document.read_text()):
                link = urlsplit(target)
                if link.scheme or not link.path:
                    continue
                with self.subTest(document=document.relative_to(ROOT), target=target):
                    path = (document.parent / link.path).resolve()
                    self.assertTrue(path.is_relative_to(ROOT) and path.is_file(), path)
