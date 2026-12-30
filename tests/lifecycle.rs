use satuk::config::Config;
use satuk::schema;
use satukthemes::profiles::{Library, NAMES};
use satukthemes::resolve::resolve;
use satukthemes::store::{Store, StoreError};

fn scratch(tag: &str) -> std::path::PathBuf {
    let root =
        std::env::temp_dir().join(format!("satuk-themes-life-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("scratch dir");
    root
}

fn resolved_for(library: &Library, name: &str, base: &Config) -> satukthemes::resolve::Resolved {
    let doc = library.flatten(name).expect("flatten succeeds");
    resolve(base, &doc).expect("resolve succeeds")
}

#[test]
fn apply_then_rollback_round_trips() {
    let root = scratch("roundtrip");
    let store = Store::open_at(root.clone());
    let library = Library::builtin();
    let base = Config::default();
    let applied = store
        .apply(
            "expressive",
            &resolved_for(&library, "expressive", &base),
            &base,
        )
        .expect("first apply");
    assert_eq!(store.pointer().as_deref(), Some("expressive"));
    let first_resolved = store.resolved_text().expect("resolved document");
    let first_parsed = schema::parse(&first_resolved).expect("resolved parses");
    assert_eq!(first_parsed.desktop.theme, "expressive");
    assert!(store.snapshots().len() == 1);
    assert!(applied.snapshot.ends_with("-system.toml"));

    let rolled = store.rollback().expect("rollback");
    assert_eq!(rolled.theme, "system");
    assert_eq!(store.pointer().as_deref(), Some("system"));
    let restored = store.resolved_text().expect("restored document");
    assert_eq!(restored, schema::to_toml(&base));
    assert!(store.snapshots().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn second_apply_snapshots_the_previous_theme() {
    let root = scratch("second");
    let store = Store::open_at(root.clone());
    let library = Library::builtin();
    let base = Config::default();
    store
        .apply("minimal", &resolved_for(&library, "minimal", &base), &base)
        .expect("first apply");
    store
        .apply(
            "expressive",
            &resolved_for(&library, "expressive", &base),
            &base,
        )
        .expect("second apply");
    let snapshots = store.snapshots();
    assert_eq!(snapshots.len(), 2);
    assert_eq!(snapshots[0].theme, "system");
    assert_eq!(snapshots[1].theme, "minimal");
    let rolled = store.rollback().expect("rollback to minimal");
    assert_eq!(rolled.theme, "minimal");
    assert_eq!(store.pointer().as_deref(), Some("minimal"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_failing_apply_preserves_the_previous_state() {
    let root = scratch("failing");
    let store = Store::open_at(root.clone());
    let library = Library::builtin();
    let base = Config::default();
    store
        .apply("minimal", &resolved_for(&library, "minimal", &base), &base)
        .expect("first apply");
    let before = store.resolved_text().expect("state before");
    let pointer_before = store.pointer();

    let broken_text = LOW_CONTRAST_TEXT;
    let broken = satukthemes::preset::parse(broken_text).expect("broken parses structurally");
    let broken_resolved = resolve(&base, &broken).expect("tokens exist");
    assert!(broken_resolved.has_errors());
    let failure = store.apply("broken", &broken_resolved, &base);
    assert_eq!(failure.expect_err("apply refuses"), StoreError::Invalid);
    assert_eq!(store.resolved_text().as_deref(), Some(before.as_str()));
    assert_eq!(store.pointer(), pointer_before);
    let _ = std::fs::remove_dir_all(&root);
}

const LOW_CONTRAST_TEXT: &str = "schema = 1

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
fn snapshots_are_pruned_to_five() {
    let root = scratch("prune");
    let store = Store::open_at(root.clone());
    let library = Library::builtin();
    let base = Config::default();
    for index in 0..8 {
        let name = NAMES[index % NAMES.len()];
        let resolved = resolved_for(&library, name, &base);
        store.apply(name, &resolved, &base).expect("apply");
    }
    let snapshots = store.snapshots();
    assert_eq!(snapshots.len(), satukthemes::store::SNAPSHOT_LIMIT);
    let oldest = snapshots.first().expect("oldest kept");
    let newest = snapshots.last().expect("newest kept");
    assert!(oldest.file < newest.file);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rollback_without_snapshots_is_reported() {
    let root = scratch("empty");
    let store = Store::open_at(root.clone());
    assert_eq!(
        store.rollback().expect_err("no snapshot"),
        StoreError::Missing
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn corrupt_snapshots_are_rejected() {
    let root = scratch("corrupt");
    let store = Store::open_at(root.clone());
    let snapshot_dir = root.join("snapshots");
    std::fs::create_dir_all(&snapshot_dir).expect("snapshot dir");
    std::fs::write(snapshot_dir.join("1-0000-balanced.toml"), "not toml [[").expect("write");
    assert_eq!(
        store.rollback().expect_err("corrupt snapshot"),
        StoreError::Invalid
    );
    let _ = std::fs::remove_dir_all(&root);
}
