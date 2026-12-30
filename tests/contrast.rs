use satuk::config::Config;
use satukthemes::locale::Catalog;
use satukthemes::profiles::Library;
use satukthemes::resolve::resolve;

const LOW_CONTRAST: &str = "schema = 1

[theme]
name = \"lowcontrast\"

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
fn a_low_contrast_pair_is_rejected_with_the_measured_ratio() {
    let library = Library::builtin();
    library.flatten("balanced").expect("builtin flattens");
    let doc = satukthemes::preset::parse(LOW_CONTRAST).expect("document parses");
    let resolved = resolve(&Config::default(), &doc).expect("tokens exist");
    assert!(resolved.has_errors());
    let english = Catalog::english();
    let rendered: Vec<String> = resolved
        .diagnostics
        .iter()
        .map(|found| english.format_map(&found.key, &found.args))
        .collect();
    let joined = rendered.join("\n");
    assert!(joined.contains("4.5"), "{joined}");
    assert!(joined.contains(" to 1"), "{joined}");
    let has_ratio = rendered.iter().any(|found| {
        found.contains("0.9")
            || found.contains("1.")
            || found.contains("2.")
            || found.contains("3.")
    });
    assert!(has_ratio, "{joined}");
    assert!(joined.contains("background"), "{joined}");
    assert!(joined.contains("accent"), "{joined}");
}

#[test]
fn the_ratio_is_reported_in_turkish_as_well() {
    let doc = satukthemes::preset::parse(LOW_CONTRAST).expect("document parses");
    let resolved = resolve(&Config::default(), &doc).expect("tokens exist");
    let turkish = Catalog::load("tr");
    let rendered: Vec<String> = resolved
        .diagnostics
        .iter()
        .map(|found| turkish.format_map(&found.key, &found.args))
        .collect();
    let joined = rendered.join("\n");
    assert!(joined.contains("karşıtlık"), "{joined}");
    assert!(joined.contains("katı"), "{joined}");
}

#[test]
fn the_builtins_pass_their_contrast_minima() {
    let library = Library::builtin();
    for name in ["minimal", "balanced", "expressive"] {
        let doc = library.flatten(name).expect("flatten succeeds");
        let resolved = resolve(&Config::default(), &doc).expect("resolve succeeds");
        assert!(!resolved.has_errors(), "{name} must pass contrast");
    }
}
