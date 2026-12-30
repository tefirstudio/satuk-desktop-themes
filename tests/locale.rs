use satukthemes::locale::{Catalog, SOURCES, primary_language};

fn keys(source: &(&str, &str)) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(document) = source.1.parse::<toml_edit::DocumentMut>() {
        for (key, item) in document.iter() {
            if item.as_value().and_then(|value| value.as_str()).is_some() {
                found.push(key.to_string());
            }
        }
    }
    found.sort();
    found
}

#[test]
fn catalogs_are_complete_and_consistent() {
    let english = keys(&SOURCES[0]);
    let turkish = keys(&SOURCES[1]);
    assert!(!english.is_empty());
    assert_eq!(english, turkish);
    let english_catalog = Catalog::load("en");
    let turkish_catalog = Catalog::load("tr");
    assert!(english_catalog.missing().is_empty());
    assert!(turkish_catalog.missing().is_empty());
}

#[test]
fn turkish_strings_use_real_turkish_letters() {
    let turkish = Catalog::load("tr");
    let contrast = turkish.text("themes.colors.contrast");
    assert!(contrast.contains('ı'), "{contrast}");
    assert!(contrast.contains("ş"), "{contrast}");
    let english = Catalog::english();
    assert_eq!(english.language(), "en");
    assert_eq!(turkish.language(), "tr");
}

#[test]
fn arguments_round_trip_case_and_diacritics() {
    let turkish = Catalog::load("tr");
    let rendered = turkish.format("themes.pack.path", &[("entry", "Duvar/waLLet.png")]);
    assert!(rendered.contains("waLLet.png"), "{rendered}");
    let english = Catalog::english();
    let rendered = english.format_map(
        "themes.resolve.wallpaper-missing",
        &std::collections::BTreeMap::from([(
            "path".to_string(),
            "Görseller/İzmir/waLLet.png".to_string(),
        )]),
    );
    assert!(rendered.contains("İzmir"), "{rendered}");
    assert!(rendered.contains("waLLet"), "{rendered}");
}

#[test]
fn language_selection_follows_the_environment_order() {
    let order =
        |get: &dyn Fn(&str) -> Option<String>| Catalog::from_env(get).language().to_string();
    let english_environment = |name: &str| match name {
        "LC_ALL" => Some("C".to_string()),
        "LANG" => Some("en_US.UTF-8".to_string()),
        _ => None,
    };
    assert_eq!(order(&english_environment), "en");
    let turkish_environment = |name: &str| match name {
        "LC_MESSAGES" => Some("tr_TR.UTF-8".to_string()),
        "LANG" => Some("en_US.UTF-8".to_string()),
        _ => None,
    };
    assert_eq!(order(&turkish_environment), "tr");
    let list_environment = |name: &str| match name {
        "LANGUAGE" => Some("de:tr:en".to_string()),
        _ => None,
    };
    assert_eq!(order(&list_environment), "tr");
    let unknown_environment = |name: &str| match name {
        "LC_ALL" => Some("xx_YY".to_string()),
        _ => None,
    };
    assert_eq!(order(&unknown_environment), "en");
    let empty = |_name: &str| None;
    assert_eq!(order(&empty), "en");
}

#[test]
fn primary_language_normalises_tags() {
    assert_eq!(primary_language("tr_TR.UTF-8").as_deref(), Some("tr"));
    assert_eq!(primary_language("en").as_deref(), Some("en"));
    assert_eq!(primary_language("C"), None);
    assert_eq!(primary_language("POSIX"), None);
    assert_eq!(primary_language(""), None);
    assert_eq!(primary_language("1nvalid"), None);
}

#[test]
fn wallpaper_paths_confine_to_the_theme_directory() {
    use satukthemes::tokens::wallpaper_path_ok;
    assert!(wallpaper_path_ok("assets/waLLet.png"));
    assert!(wallpaper_path_ok("DuvarKâğıdı/İzmir.png"));
    assert!(!wallpaper_path_ok("/etc/passwd"));
    assert!(!wallpaper_path_ok("../outside.png"));
    assert!(!wallpaper_path_ok("assets/../outside.png"));
    assert!(!wallpaper_path_ok("~/home.png"));
    assert!(!wallpaper_path_ok("assets/~user.png"));
    assert!(!wallpaper_path_ok(""));
    assert!(!wallpaper_path_ok("trailing/"));
    assert!(!wallpaper_path_ok("double//slash.png"));
    assert!(!wallpaper_path_ok("C:\\windows\\path.png"));
}
