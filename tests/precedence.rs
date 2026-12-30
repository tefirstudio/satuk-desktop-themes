use satuk::config::Config;
use satuk::layout::LayoutMode;
use satukthemes::profiles::Library;
use satukthemes::resolve::resolve;

#[test]
fn user_explicit_values_beat_theme_suggestions() {
    let library = Library::builtin();
    let doc = library.flatten("balanced").expect("flatten succeeds");
    let mut base = Config::default();
    base.desktop.radius = 24;
    base.desktop.gaps = 20;
    base.desktop.layout = LayoutMode::Floating;
    let resolved = resolve(&base, &doc).expect("resolve succeeds");
    assert_eq!(resolved.config.desktop.radius, 24);
    assert_eq!(resolved.config.desktop.gaps, 20);
    assert_eq!(resolved.config.desktop.layout, LayoutMode::Floating);
    let ignored: Vec<String> = resolved
        .diagnostics
        .iter()
        .map(|found| found.key.clone())
        .collect();
    assert!(
        ignored
            .iter()
            .all(|found| found == "themes.resolve.overrides")
    );
    assert_eq!(ignored.len(), 2);
}

#[test]
fn theme_suggestions_apply_on_untouched_settings() {
    let library = Library::builtin();
    let doc = library.flatten("balanced").expect("flatten succeeds");
    let base = Config::default();
    let resolved = resolve(&base, &doc).expect("resolve succeeds");
    assert_eq!(resolved.config.desktop.radius, 8);
    assert_eq!(resolved.config.desktop.gaps, 6);
    assert_eq!(resolved.config.desktop.profile.name(), "balanced");
    assert_eq!(resolved.config.effects.motion.name(), "system");
    assert!(resolved.diagnostics.is_empty());
}

#[test]
fn theme_tokens_fill_visuals_without_rewriting_layout() {
    let library = Library::builtin();
    let doc = library.flatten("expressive").expect("flatten succeeds");
    let base = Config::default();
    let resolved = resolve(&base, &doc).expect("resolve succeeds");
    assert_eq!(resolved.config.bindings, base.bindings);
    assert_eq!(resolved.config.workspaces, base.workspaces);
    assert_eq!(resolved.config.panels, base.panels);
    assert_eq!(resolved.config.rules, base.rules);
    assert_eq!(resolved.config.performance, base.performance);
    assert_eq!(resolved.config.desktop.theme, "expressive");
}

#[test]
fn partial_explicit_values_keep_only_their_fields() {
    let library = Library::builtin();
    let doc = library.flatten("expressive").expect("flatten succeeds");
    let mut base = Config::default();
    base.effects.blur = true;
    let resolved = resolve(&base, &doc).expect("resolve succeeds");
    assert!(resolved.config.effects.blur);
    assert_eq!(resolved.config.desktop.radius, 16);
    let warnings = resolved
        .diagnostics
        .iter()
        .filter(|found| found.key == "themes.resolve.overrides")
        .count();
    assert_eq!(warnings, 1);
}
