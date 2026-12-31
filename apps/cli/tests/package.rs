//! The installed package must resolve its own manifests, hooks and skill references.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn json(path: &str) -> Value {
    serde_json::from_slice(&fs::read(Path::new(ROOT).join(path)).unwrap()).unwrap()
}

#[test]
fn manifests_reference_the_distributed_package() {
    let plugin = json("plugin.json");
    let claude = json(".claude-plugin/plugin.json");
    let version = Command::new(env!("CARGO_BIN_EXE_harness"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(version.status.success());
    let version = std::str::from_utf8(&version.stdout).unwrap().trim();
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
    for manifest in [&plugin, &claude] {
        assert_eq!(manifest["name"], "harness");
        assert_eq!(manifest["version"], version);
    }
    let root = Path::new(ROOT).canonicalize().unwrap();
    let openai = &plugin["extensions"]["com.openai"];
    let interface = &openai["interface"];
    let check_icon = |field: &str, value: &Value| {
        let path = value
            .as_str()
            .unwrap_or_else(|| panic!("missing {field} path"));
        assert!(path.starts_with("./"), "{field}: {path}");
        let icon = root
            .join(path)
            .canonicalize()
            .unwrap_or_else(|e| panic!("{field}: {path}: {e}"));
        assert!(icon.is_file() && icon.starts_with(&root), "{field}: {path}");
    };
    check_icon("icon", &claude["icon"]);
    check_icon("logo", &interface["logo"]);
    check_icon("composerIcon", &interface["composerIcon"]);
    for field in ["logoDark", "composerIconDark"] {
        if let Some(path) = interface.get(field) {
            check_icon(field, path);
        }
    }
    let intro = root.join(openai["onboardingSkill"].as_str().unwrap());
    let skills = root.join(claude["skills"].as_str().unwrap());
    assert!(intro.is_file());
    assert_eq!(intro.file_name().unwrap(), "SKILL.md");
    assert_eq!(intro.parent().unwrap().parent().unwrap(), skills);
    let hooks = json(claude["hooks"].as_str().unwrap());
    for event in ["SessionStart", "PostToolUse", "PostToolUseFailure"] {
        let command = hooks["hooks"][event][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert!(command.contains("hook --host claude"), "{event}: {command}");
    }
}

#[test]
fn packaged_skills_have_discoverable_names_and_descriptions() {
    let manifest = json(".claude-plugin/plugin.json");
    let skills = Path::new(ROOT).join(manifest["skills"].as_str().unwrap());
    assert_eq!(skills, Path::new(ROOT).join("skills"));
    for entry in fs::read_dir(skills).unwrap() {
        let entry = entry.unwrap();
        if !entry.path().is_dir() {
            continue;
        }
        let path = entry.path().join("SKILL.md");
        let source =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        // The package uses single-line scalars for the two discovery fields.
        let mut lines = source.lines();
        assert_eq!(lines.next(), Some("---"), "{}", path.display());
        let header: Vec<_> = lines.by_ref().take_while(|s| *s != "---").collect();
        assert!(
            lines.any(|s| !s.trim().is_empty()),
            "Missing body or closing delimiter in {}",
            path.display()
        );
        let field = |key: &str| {
            let mut values = header.iter().filter_map(|line| {
                let (name, value) = line.split_once(':')?;
                (name == key).then(|| value.trim().trim_matches(['"', '\'']).trim())
            });
            let value = values.next().unwrap_or_default();
            assert!(
                !value.is_empty() && !value.starts_with('#') && values.next().is_none(),
                "Missing, empty or duplicate {key} in {}",
                path.display()
            );
            value
        };
        assert_eq!(
            field("name"),
            entry.file_name().to_str().unwrap(),
            "{}",
            path.display()
        );
        field("description");
    }
}

fn check_links(root: &Path, dir: &Path) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            check_links(root, &path);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            let source = fs::read_to_string(&path).unwrap();
            for link in source.split("](").skip(1) {
                let target = link.split([')', '?', '#']).next().unwrap();
                if target.is_empty() || target.contains(':') {
                    continue;
                }
                let resolved = dir
                    .join(target)
                    .canonicalize()
                    .unwrap_or_else(|e| panic!("{} links to {target}: {e}", path.display()));
                assert!(
                    resolved.is_file() && resolved.starts_with(root),
                    "{} links outside the package: {target}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn local_skill_references_resolve_inside_plugin() {
    let root = Path::new(ROOT).canonicalize().unwrap();
    check_links(&root, &root.join("skills"));
}
