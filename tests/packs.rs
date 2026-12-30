use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use satuk::config::Config;
use satukthemes::export;
use satukthemes::import::{self, ImportError};
use satukthemes::preset;
use satukthemes::profiles::{Entry, Library, Source};
use satukthemes::resolve::resolve;

const USER_THEME: &str = "schema = 1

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

fn scratch(tag: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("satuk-themes-pack-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("scratch dir");
    root
}

fn tar(dir: &Path, out: &Path, extra: &[&str]) {
    let mut command = Command::new("tar");
    command.arg("-c").arg("-f").arg(out).arg("-C").arg(dir);
    for argument in extra {
        command.arg(argument);
    }
    let status = command.status().expect("tar runs");
    assert!(status.success());
}

fn user_entry(dir: &Path) -> Entry {
    fs::create_dir_all(dir.join("assets")).expect("assets dir");
    fs::write(dir.join("theme.toml"), USER_THEME).expect("theme file");
    fs::write(dir.join("assets/waLLet.png"), b"PNGDATA-waLLet").expect("asset");
    let doc = preset::parse(USER_THEME).expect("user theme parses");
    Entry {
        name: doc.name.clone().expect("name"),
        source: Source::User,
        doc: Some(doc),
        problems: Vec::new(),
    }
}

#[test]
fn export_then_import_preserves_resolved_tokens() {
    let home = scratch("cycle-home");
    let out = scratch("cycle-out");
    let entry = user_entry(&home);
    let pack = export::build(&entry, Some(&home)).expect("pack builds");
    let archive = out.join("orchard.tar");
    export::write_tar(&pack, &archive).expect("tar writes");
    assert!(archive.exists());

    let fresh = scratch("cycle-fresh");
    let imported = import::import(&archive, &fresh).expect("import succeeds");
    assert_eq!(imported.name, "orchard");
    let imported_text =
        fs::read_to_string(fresh.join("orchard").join("theme.toml")).expect("theme");
    let doc = preset::parse(&imported_text).expect("imported theme parses");
    let original = preset::materialize(entry.doc.as_ref().expect("original doc")).expect("tokens");
    let tokens = preset::materialize(&doc).expect("tokens");
    assert_eq!(tokens, original);
    assert_eq!(
        fs::read(fresh.join("orchard").join("assets/waLLet.png")).expect("asset"),
        b"PNGDATA-waLLet"
    );
    let resolved_before =
        resolve(&Config::default(), entry.doc.as_ref().expect("doc")).expect("resolve");
    let resolved_after = resolve(&Config::default(), &doc).expect("resolve");
    assert_eq!(resolved_before.tokens, resolved_after.tokens);
    for name in ["minimal", "balanced", "expressive", "resolved"] {
        assert!(!satukthemes::profiles::Library::valid_user_name(name));
    }
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn import_rejects_oversized_packs() {
    let home = scratch("size");
    let out = scratch("size-out");
    let big = vec![b'x'; 9 * 1024 * 1024];
    fs::create_dir_all(&home).expect("staging");
    fs::write(home.join("big.bin"), &big).expect("big file");
    let archive = out.join("big.tar");
    tar(&home, &archive, &["big.bin"]);
    let fresh = scratch("size-fresh");
    let error = import::import(&archive, &fresh).expect_err("too large");
    assert!(matches!(error, ImportError::TooLarge(size) if size > import::MAX_PACK_BYTES));
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn import_rejects_path_traversal() {
    let home = scratch("traversal");
    let out = scratch("traversal-out");
    fs::create_dir_all(&home).expect("staging");
    fs::write(home.join("theme.toml"), USER_THEME).expect("theme");
    let archive = out.join("evil.tar");
    let mut command = Command::new("tar");
    command
        .arg("-c")
        .arg("-f")
        .arg(&archive)
        .arg("-C")
        .arg(&home)
        .arg("--transform=s,^,../,")
        .arg("theme.toml");
    let status = command.status().expect("tar runs");
    assert!(status.success());
    let fresh = scratch("traversal-fresh");
    let error = import::import(&archive, &fresh).expect_err("traversal rejected");
    assert!(matches!(error, ImportError::UnsafePath(entry) if entry.contains("..")));
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn import_rejects_symlink_entries() {
    let home = scratch("symlink");
    let out = scratch("symlink-out");
    fs::create_dir_all(&home).expect("staging");
    fs::write(home.join("theme.toml"), USER_THEME).expect("theme");
    fs::write(home.join("target.txt"), b"data").expect("target");
    #[cfg(unix)]
    std::os::unix::fs::symlink(home.join("target.txt"), home.join("link.toml"))
        .expect("symlink created");
    let archive = out.join("links.tar");
    tar(&home, &archive, &["theme.toml", "link.toml", "target.txt"]);
    let fresh = scratch("symlink-fresh");
    let error = import::import(&archive, &fresh).expect_err("symlink rejected");
    assert!(matches!(error, ImportError::NotRegular(_)));
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn import_rejects_checksum_mismatches_and_missing_sums() {
    let home = scratch("checksum");
    let out = scratch("checksum-out");
    fs::create_dir_all(&home).expect("staging");
    fs::write(home.join("theme.toml"), USER_THEME).expect("theme");
    fs::write(
        home.join("SHA256SUMS"),
        "0000000000000000000000000000000000000000000000000000000000000000  theme.toml\n",
    )
    .expect("sums");
    let archive = out.join("badsums.tar");
    tar(&home, &archive, &["theme.toml", "SHA256SUMS"]);
    let fresh = scratch("checksum-fresh");
    let error = import::import(&archive, &fresh).expect_err("checksum mismatch");
    assert!(matches!(error, ImportError::Checksum(path) if path == "theme.toml"));
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&fresh);

    let bare = scratch("checksum-bare");
    fs::write(bare.join("theme.toml"), USER_THEME).expect("theme");
    let archive = out.join("nosums.tar");
    tar(&bare, &archive, &["theme.toml"]);
    let fresh = scratch("checksum-fresh2");
    assert!(matches!(
        import::import(&archive, &fresh).expect_err("sums required"),
        ImportError::MissingSums
    ));
    let _ = fs::remove_dir_all(&bare);
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn import_rejects_names_that_collide_with_builtins() {
    let home = scratch("collide");
    let out = scratch("collide-out");
    let text = satukthemes::profiles::BALANCED.to_string();
    fs::create_dir_all(&home).expect("staging");
    fs::write(home.join("theme.toml"), &text).expect("theme");
    let entry = Entry {
        name: "balanced".to_string(),
        source: Source::User,
        doc: preset::parse(&text).ok(),
        problems: Vec::new(),
    };
    let pack = export::build(&entry, Some(&home)).expect("pack builds");
    let archive = out.join("balanced.tar");
    export::write_tar(&pack, &archive).expect("tar writes");
    let fresh = scratch("collide-fresh");
    let error = import::import(&archive, &fresh).expect_err("builtin name rejected");
    assert!(matches!(error, ImportError::Invalid));
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn import_refuses_to_overwrite_existing_themes() {
    let home = scratch("overwrite");
    let out = scratch("overwrite-out");
    let entry = user_entry(&home);
    let pack = export::build(&entry, Some(&home)).expect("pack builds");
    let archive = out.join("orchard.tar");
    export::write_tar(&pack, &archive).expect("tar writes");
    let fresh = scratch("overwrite-fresh");
    import::import(&archive, &fresh).expect("first import");
    let error = import::import(&archive, &fresh).expect_err("second import");
    assert!(matches!(error, ImportError::Exists(_)));
    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&fresh);
}

#[test]
fn exported_packs_stay_under_the_size_limit() {
    let home = scratch("exportsize");
    let entry = user_entry(&home);
    let pack = export::build(&entry, Some(&home)).expect("pack builds");
    let total: u64 = pack
        .files
        .iter()
        .map(|file| file.content.len() as u64)
        .sum();
    assert!(total <= export::MAX_PACK_BYTES);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn sums_cover_every_pack_entry() {
    let home = scratch("sums");
    let entry = user_entry(&home);
    let pack = export::build(&entry, Some(&home)).expect("pack builds");
    let sums = pack
        .files
        .iter()
        .find(|file| file.path == "SHA256SUMS")
        .expect("sums file");
    let sums_text = String::from_utf8(sums.content.clone()).expect("sums are text");
    let listed: Vec<&str> = sums_text.lines().filter(|line| !line.is_empty()).collect();
    let paths: Vec<String> = pack
        .files
        .iter()
        .filter(|file| file.path != "SHA256SUMS")
        .map(|file| file.path.clone())
        .collect();
    assert_eq!(listed.len(), paths.len());
    for path in &paths {
        assert!(sums_text.contains(path.as_str()));
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn library_skips_broken_user_themes_without_panicking() {
    let home = scratch("broken-user");
    let store_dir = home.join("satuk-desktop").join("themes");
    let store = satukthemes::store::Store::open_at(store_dir);
    store
        .write_user("broken", "schema = 1\n[bogus]\n")
        .expect("write");
    let library = Library::load(|name| {
        if name == "XDG_CONFIG_HOME" {
            Some(home.display().to_string())
        } else {
            None
        }
    });
    let entry = library.get("broken").expect("entry exists");
    assert!(!entry.is_valid());
    assert!(library.flatten("broken").is_err());
    let _ = fs::remove_dir_all(&home);
}
