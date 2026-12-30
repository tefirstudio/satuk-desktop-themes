use satuk::config::Config;
use satukthemes::preset;
use satukthemes::profiles::{Library, NAMES};
use satukthemes::resolve::resolve;
use satukthemes::tokens::{MotionLimits, Shape, Spacing, Tokens};

#[test]
fn every_builtin_parses_and_resolves_with_zero_diagnostics() {
    let library = Library::builtin();
    for name in NAMES {
        let doc = library.flatten(name).expect("flatten succeeds");
        let resolved = resolve(&Config::default(), &doc).expect("resolve succeeds");
        assert!(
            resolved.diagnostics.is_empty(),
            "{name}: {:?}",
            resolved.diagnostics
        );
        assert_eq!(resolved.theme, name);
    }
}

#[test]
fn builtins_are_mutually_distinct() {
    let library = Library::builtin();
    let mut tokens: Vec<Tokens> = Vec::new();
    for name in NAMES {
        let doc = library.flatten(name).expect("flatten succeeds");
        let resolved = resolve(&Config::default(), &doc).expect("resolve succeeds");
        tokens.push(resolved.tokens);
    }
    for first in 0..tokens.len() {
        for second in (first + 1)..tokens.len() {
            assert_ne!(tokens[first], tokens[second]);
        }
    }
}

#[test]
fn profiles_keep_the_documented_character() {
    let library = Library::builtin();
    let minimal = library.flatten("minimal").expect("flatten");
    let balanced = library.flatten("balanced").expect("flatten");
    let expressive = library.flatten("expressive").expect("flatten");
    let minimal_tokens = preset::materialize(&minimal).expect("tokens");
    let balanced_tokens = preset::materialize(&balanced).expect("tokens");
    let expressive_tokens = preset::materialize(&expressive).expect("tokens");
    assert_eq!(
        minimal_tokens.shape,
        Shape {
            radius: 0,
            border_width: 1
        }
    );
    assert!(!minimal_tokens.motion.allowed);
    assert_eq!(minimal_tokens.motion.duration_ms, 0);
    assert_eq!(
        balanced_tokens.motion,
        MotionLimits {
            duration_ms: 120,
            allowed: true,
            reduced: false
        }
    );
    assert_eq!(balanced_tokens.spacing.panel_height, 32);
    assert_eq!(expressive_tokens.motion.duration_ms, 400);
    assert!(expressive_tokens.motion.allowed);
    assert!(expressive_tokens.shape.radius > balanced_tokens.shape.radius);
    assert!(expressive_tokens.typography.scale > 1.0);
    assert!(expressive_tokens.spacing.unit > balanced_tokens.spacing.unit);
}

#[test]
fn resolved_config_round_trips_through_the_core_schema() {
    let library = Library::builtin();
    for name in NAMES {
        let doc = library.flatten(name).expect("flatten succeeds");
        let resolved = resolve(&Config::default(), &doc).expect("resolve succeeds");
        let text = resolved.config_text();
        let parsed = satuk::schema::parse(&text).expect("round trip parses");
        assert_eq!(parsed.desktop.theme, name);
        assert_eq!(parsed.desktop.radius, resolved.config.desktop.radius);
        assert_eq!(parsed.effects.motion, resolved.config.effects.motion);
    }
}

#[test]
fn resolution_never_touches_keybindings() {
    let library = Library::builtin();
    let base = Config::default();
    for name in NAMES {
        let doc = library.flatten(name).expect("flatten succeeds");
        let resolved = resolve(&base, &doc).expect("resolve succeeds");
        assert_eq!(resolved.config.bindings, base.bindings);
    }
}

#[test]
fn spacing_and_shape_stay_within_core_bounds() {
    let library = Library::builtin();
    for name in NAMES {
        let doc = library.flatten(name).expect("flatten succeeds");
        let tokens = preset::materialize(&doc).expect("tokens");
        let spacing: Spacing = tokens.spacing;
        assert!((2..=16).contains(&spacing.unit));
        assert!((0..=256).contains(&spacing.gaps));
        assert!((0..=128).contains(&spacing.outer_gaps));
        assert!((8..=512).contains(&spacing.panel_height));
        let shape: Shape = tokens.shape;
        assert!((0..=64).contains(&shape.radius));
        assert!((0..=8).contains(&shape.border_width));
    }
}
