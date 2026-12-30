use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_satuk-themes")
}

fn scratch(tag: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("satuk-themes-cli-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("scratch dir");
    root
}

fn run(home: &PathBuf, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(binary())
        .args(args)
        .env("XDG_CONFIG_HOME", home)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANGUAGE")
        .env("LANG", "C")
        .output()
        .expect("binary runs");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn version_prints_name_and_version() {
    let home = scratch("version");
    let (code, out, _) = run(&home, &["version"]);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "satuk-themes 0.1.0");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn list_marks_builtins_and_supports_json() {
    let home = scratch("list");
    let (code, out, _) = run(&home, &["list"]);
    assert_eq!(code, 0);
    assert!(out.contains("minimal builtin"), "{out}");
    assert!(out.contains("expressive builtin"), "{out}");
    let (code, out, _) = run(&home, &["list", "--json"]);
    assert_eq!(code, 0);
    let parsed: serde_json::Value = serde_json::from_str(out.trim()).expect("json list");
    assert_eq!(parsed.as_array().expect("array").len(), 3);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn show_prints_tokens_and_json() {
    let home = scratch("show");
    let (code, out, _) = run(&home, &["show", "minimal"]);
    assert_eq!(code, 0);
    assert!(out.contains("radius 0"), "{out}");
    assert!(out.contains("#101216"), "{out}");
    let (code, out, _) = run(&home, &["show", "balanced", "--json"]);
    assert_eq!(code, 0);
    let parsed: serde_json::Value = serde_json::from_str(out.trim()).expect("json show");
    assert_eq!(parsed["name"], "balanced");
    assert_eq!(parsed["tokens"]["colors"]["background"], "#171922");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn preview_exit_codes_follow_the_contract() {
    let home = scratch("preview");
    let base = home.join("base.toml");
    fs::write(&base, "version = 1\n").expect("base config");
    let (code, _, _) = run(&home, &["unknown-command"]);
    assert_eq!(code, 1);
    let (code, _, _) = run(
        &home,
        &[
            "preview",
            "missing-preset",
            "--file",
            base.to_str().expect("path"),
        ],
    );
    assert_eq!(code, 3);
    let (code, _, _) = run(
        &home,
        &[
            "preview",
            "balanced",
            "--file",
            home.join("missing.toml").to_str().expect("path"),
        ],
    );
    assert_eq!(code, 2);
    let broken = home.join("broken.toml");
    fs::write(&broken, "version = 1\n[bogus]\n").expect("broken config");
    let (code, _, err) = run(
        &home,
        &[
            "preview",
            "balanced",
            "--file",
            broken.to_str().expect("path"),
        ],
    );
    assert_eq!(code, 1);
    assert!(err.contains("config.unknown-section"), "{err}");
    let (code, out, err) = run(
        &home,
        &[
            "preview",
            "balanced",
            "--file",
            base.to_str().expect("path"),
        ],
    );
    assert_eq!(code, 0, "{err}");
    let parsed = satuk::schema::parse(out.trim()).expect("preview output parses");
    assert_eq!(parsed.desktop.theme, "balanced");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn apply_and_rollback_and_reset_run_without_a_session() {
    let home = scratch("lifecycle");
    let base = home.join("base.toml");
    fs::write(&base, "version = 1\n").expect("base config");
    let (code, _, err) = run(&home, &["apply", "expressive"]);
    assert_eq!(code, 0, "{err}");
    let (_, out, _) = run(&home, &["list"]);
    assert!(out.contains("expressive builtin active"), "{out}");
    let resolved = home
        .join("satuk-desktop")
        .join("themes")
        .join("resolved.toml");
    let before = fs::read_to_string(&resolved).expect("resolved state");
    let pointer = home.join("satuk-desktop").join("themes").join("active");
    assert_eq!(
        fs::read_to_string(&pointer).expect("pointer").trim(),
        "expressive"
    );

    let (code, out, _) = run(&home, &["rollback"]);
    assert_eq!(code, 0);
    assert!(out.contains("snapshot"), "{out}");
    let after = fs::read_to_string(&resolved).expect("restored state");
    assert_ne!(before, after);

    let (code, out, _) = run(&home, &["reset"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("balanced"), "{out}");
    assert_eq!(
        fs::read_to_string(&pointer).expect("pointer").trim(),
        "balanced"
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn a_failed_apply_keeps_the_store_untouched() {
    let home = scratch("invalid");
    fs::create_dir_all(home.join("satuk-desktop").join("themes")).expect("store dir");
    let store = home.join("satuk-desktop").join("themes");
    fs::write(store.join("active"), "balanced\n").expect("pointer");
    let theme_dir = store.join("broken");
    fs::create_dir_all(&theme_dir).expect("theme dir");
    fs::write(theme_dir.join("theme.toml"), LOW_CONTRAST).expect("broken theme");
    let (code, _, err) = run(&home, &["apply", "broken"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("4.5") || err.contains("contrast"), "{err}");
    assert_eq!(
        fs::read_to_string(store.join("active"))
            .expect("pointer")
            .trim(),
        "balanced"
    );
    assert!(!store.join("resolved.toml").exists());
    let _ = fs::remove_dir_all(&home);
}

pub const LOW_CONTRAST: &str = "schema = 1

[theme]
name = \"broken\"

[colors]
background = \"#101216\"
surface = \"#171a20\"
text = \"#8a8f99\"
text-muted = \"#8a8f99\"
accent = \"#101216\"
accent-text = \"#161a22\"
border = \"#2a2f3a\"
focus = \"#12151b\"
danger = \"#e62d42\"

[type]
scale = 1.0
family = \"system\"
weight = \"regular\"

[spacing]
unit = 4
gaps = 6
outer-gaps = 8
panel-height = 32

[shape]
radius = 8
border-width = 1

[motion]
duration-ms = 120
allowed = true
reduced = false
";

#[test]
fn export_then_import_through_the_command_line() {
    let home = scratch("packs");
    let theme_dir = home.join("satuk-desktop").join("themes").join("orchard");
    fs::create_dir_all(theme_dir.join("assets")).expect("theme dir");
    fs::write(theme_dir.join("theme.toml"), ORCHARD).expect("theme");
    fs::write(theme_dir.join("assets/waLLet.png"), b"PNGDATA").expect("asset");
    let out = home.join("orchard.tar");
    let (code, _, err) = run(
        &home,
        &["export", "orchard", "--out", out.to_str().expect("path")],
    );
    assert_eq!(code, 0, "{err}");
    let fresh = home.join("fresh");
    fs::create_dir_all(&fresh).expect("fresh dir");
    let (code, out, err) = run(
        &home,
        &[
            "import",
            out.to_str().expect("path"),
            "--dir",
            fresh.to_str().expect("path"),
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("orchard"), "{out}");
    let imported = fs::read_to_string(fresh.join("orchard").join("theme.toml")).expect("imported");
    assert_eq!(imported, ORCHARD);
    let base = home.join("base.toml");
    fs::write(&base, "version = 1\n").expect("base");
    let (code, _, _) = run(
        &home,
        &["preview", "orchard", "--file", base.to_str().expect("path")],
    );
    assert_eq!(code, 0);
    let _ = fs::remove_dir_all(&home);
}

const ORCHARD: &str = "schema = 1

[theme]
name = \"orchard\"

[colors]
background = \"#14180f\"
surface = \"#1e2416\"
text = \"#f0e8d8\"
text-muted = \"#b0a890\"
accent = \"#88b04b\"
accent-text = \"#10140a\"
border = \"#3a4030\"
focus = \"#ffcc66\"
danger = \"#e06c75\"

[type]
scale = 1.0
family = \"system\"
weight = \"regular\"

[spacing]
unit = 6
gaps = 8
outer-gaps = 10
panel-height = 36

[shape]
radius = 12
border-width = 2

[motion]
duration-ms = 200
allowed = true
reduced = false

[wallpaper]
path = \"assets/waLLet.png\"
mode = \"scaled\"
";

#[test]
fn diagnostics_speak_turkish_when_asked() {
    let home = scratch("turkish");
    let (code, _, _) = run(&home, &["apply", "missing"]);
    assert_eq!(code, 3);
    let output = Command::new(binary())
        .args(["apply", "missing"])
        .env("XDG_CONFIG_HOME", &home)
        .env("LC_ALL", "tr_TR.UTF-8")
        .output()
        .expect("binary runs");
    let err = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(err.contains("bulunamıyor"), "{err}");
    let _ = fs::remove_dir_all(&home);
}
