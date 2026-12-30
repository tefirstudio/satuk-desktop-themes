use satukthemes::preset;
use satukthemes::profiles::NAMES;

#[test]
fn truncating_a_preset_never_panics() {
    for name in NAMES {
        let text = satukthemes::profiles::builtin_text(name).expect("builtin text");
        for end in 0..=text.len() {
            let slice = &text[..end];
            let _ = preset::parse(slice);
        }
    }
}

#[test]
fn truncation_reports_diagnostics_or_parses() {
    let text = satukthemes::profiles::BALANCED;
    let early = &text[..40];
    let outcome = preset::parse(early);
    if let Err(problems) = outcome {
        assert!(!problems.is_empty());
    }
    let full = preset::parse(text).expect("full text parses");
    assert_eq!(full.name.as_deref(), Some("balanced"));
}

#[test]
fn flipping_bytes_never_panics() {
    for name in NAMES {
        let original = satukthemes::profiles::builtin_text(name)
            .expect("builtin text")
            .to_string();
        let bytes = original.into_bytes();
        for index in (0..bytes.len()).step_by(7) {
            let mut mutated = bytes.clone();
            mutated[index] = b'x';
            let mutated = String::from_utf8_lossy(&mutated).to_string();
            let _ = preset::parse(&mutated);
        }
    }
}
