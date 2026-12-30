use satukthemes::locale::Catalog;
use satukthemes::preset::{self, PresetDoc};
use satukthemes::profiles::Library;

const PARENT: &str = "schema = 1

[theme]
name = \"parent\"

[colors]
background = \"#101216\"
surface = \"#171a20\"
text = \"#e8eaed\"
text-muted = \"#b6bcc6\"
accent = \"#3584e4\"
accent-text = \"#0b1220\"
border = \"#2a2f3a\"
focus = \"#e5a50a\"
danger = \"#e62d42\"

[type]
scale = 1.0
family = \"system\"
weight = \"regular\"

[spacing]
unit = 2
gaps = 0
outer-gaps = 0
panel-height = 30
";

const CHILD: &str = "schema = 1

[theme]
name = \"child\"
base = \"parent\"

[colors]
accent = \"#7aa2f7\"
accent-text = \"#10131c\"

[shape]
radius = 8
border-width = 1

[motion]
duration-ms = 120
allowed = true
reduced = false
";

fn lookup(_name: &str) -> Option<PresetDoc> {
    None
}

#[test]
fn inheritance_merges_child_over_parent() {
    let parent = preset::parse(PARENT).expect("parent parses");
    let child = preset::parse(CHILD).expect("child parses");
    let merged = preset::flatten(&child, |name| (name == "parent").then_some(parent.clone()))
        .expect("merge succeeds");
    assert_eq!(merged.base, None);
    let tokens = preset::materialize(&merged).expect("tokens complete");
    assert_eq!(tokens.colors.accent.hex(), "#7aa2f7");
    assert_eq!(tokens.colors.background.hex(), "#101216");
    assert_eq!(tokens.spacing.unit, 2);
    assert_eq!(tokens.spacing.panel_height, 30);
    assert_eq!(tokens.shape.radius, 8);
    assert_eq!(tokens.motion.duration_ms, 120);
    assert_eq!(tokens.typography.scale, 1.0);
}

#[test]
fn a_missing_base_is_a_diagnostic_not_a_panic() {
    let child = preset::parse(CHILD).expect("child parses");
    let problems = preset::flatten(&child, lookup).expect_err("base is missing");
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].key, "themes.theme.missing-base");
    let english = Catalog::english();
    let message = english.format_map(&problems[0].key, &problems[0].args);
    assert!(message.contains("parent"), "{message}");
}

#[test]
fn a_preset_cannot_extend_itself() {
    let mut self_extension = preset::parse(CHILD).expect("child parses");
    self_extension.name = Some("child".to_string());
    self_extension.base = Some("child".to_string());
    let problems = preset::flatten(&self_extension, lookup).expect_err("self reference");
    assert_eq!(problems[0].key, "themes.theme.self");
}

#[test]
fn one_level_of_inheritance_only() {
    let parent = preset::parse(PARENT).expect("parent parses");
    let mut middle = parent.clone();
    middle.base = Some("root".to_string());
    let mut child = preset::parse(CHILD).expect("child parses");
    child.base = Some("middle".to_string());
    let problems = preset::flatten(&child, |name| (name == "middle").then_some(middle.clone()))
        .expect_err("depth exceeded");
    assert_eq!(problems[0].key, "themes.theme.depth");
}

#[test]
fn sparse_sections_are_missing_diagnostics_on_standalone_use() {
    let doc = preset::parse(CHILD).expect("sparse documents parse");
    let problems = preset::materialize(&doc).expect_err("materialize needs whole sections");
    let joined = problems
        .iter()
        .map(|found| found.field.clone().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("type.scale"), "{joined}");
    assert!(joined.contains("spacing.unit"), "{joined}");
    assert!(joined.contains("colors.background"), "{joined}");
    assert!(!joined.contains("colors.accent"), "{joined}");
}

#[test]
fn names_reject_wrong_characters() {
    let text = PARENT.replace("name = \"parent\"", "name = \"Bad Name\"");
    let problems = preset::parse(&text).expect_err("uppercase rejected");
    assert!(
        problems
            .iter()
            .any(|found| found.key == "themes.theme.name")
    );
    let text = PARENT.replace("name = \"parent\"", "name = \"\"");
    assert!(preset::parse(&text).is_err());
}

#[test]
fn unknown_sections_are_diagnostics() {
    let text = format!("{PARENT}\n[bogus]\nvalue = 1\n");
    let problems = preset::parse(&text).expect_err("unknown section");
    assert!(
        problems
            .iter()
            .any(|found| found.key == "themes.preset.unknown-section")
    );
    let text = format!("{PARENT}\n");
    let doc = preset::parse(&text).expect("clean parent parses");
    assert_eq!(doc.name.as_deref(), Some("parent"));
}

#[test]
fn schema_versions_are_enforced() {
    let text = PARENT.replace("schema = 1", "schema = 2");
    let problems = preset::parse(&text).expect_err("schema 2 rejected");
    assert!(
        problems
            .iter()
            .any(|found| found.key == "themes.preset.version")
    );
    let text = PARENT.replace("schema = 1\n", "");
    let problems = preset::parse(&text).expect_err("missing schema");
    assert!(
        problems
            .iter()
            .any(|found| found.field.as_deref() == Some("schema"))
    );
}

#[test]
fn user_themes_from_the_store_appear_in_the_library() {
    let root = std::env::temp_dir().join(format!("satuk-themes-inherit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store_dir = root.join("satuk-desktop").join("themes");
    let store = satukthemes::store::Store::open_at(store_dir);
    store
        .write_user("coastal", PARENT)
        .expect("write user theme");
    let library = Library::load(|name| {
        if name == "XDG_CONFIG_HOME" {
            Some(root.display().to_string())
        } else {
            None
        }
    });
    assert!(library.get("coastal").is_some());
    assert!(library.get("coastal").expect("entry").is_valid());
    let _ = std::fs::remove_dir_all(&root);
}
