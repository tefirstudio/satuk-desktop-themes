use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use satuk::config::Config;
use satuk::diagnostic::Diagnostic;
use satuk::schema;

use crate::export::{self, PackError};
use crate::import::{self, ImportError};
use crate::locale::Catalog;
use crate::profiles::{DEFAULT, Library, Source};
use crate::resolve::{Resolved, resolve};
use crate::store::{Store, StoreError};

pub const EXIT_OK: i32 = 0;
pub const EXIT_INVALID: i32 = 1;
pub const EXIT_UNREADABLE: i32 = 2;
pub const EXIT_NOT_FOUND: i32 = 3;

pub fn run(
    args: &[String],
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let catalog = Catalog::from_env(env);
    let Some(command) = args.first() else {
        usage(&catalog, err);
        return EXIT_INVALID;
    };
    let rest = &args[1..];
    match command.as_str() {
        "version" => {
            let _ = writeln!(
                out,
                "{}",
                catalog.format(
                    "themes.version",
                    &[("name", crate::NAME), ("version", crate::VERSION)]
                )
            );
            EXIT_OK
        }
        "list" => list(&catalog, env, rest, out, err),
        "show" => show(&catalog, env, rest, out, err),
        "preview" => preview(&catalog, env, rest, out, err),
        "apply" => apply(&catalog, env, rest, out, err),
        "rollback" => rollback(&catalog, env, out, err),
        "reset" => reset(&catalog, env, out, err),
        "export" => export_command(&catalog, env, rest, out, err),
        "import" => import_command(&catalog, env, rest, out, err),
        other => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    &catalog,
                    "themes.cli.unknown-command",
                    &[("command", other)]
                )
            );
            usage(&catalog, err);
            EXIT_INVALID
        }
    }
}

fn usage(catalog: &Catalog, sink: &mut dyn Write) -> i32 {
    let _ = writeln!(sink, "{}", catalog.text("themes.cli.usage"));
    EXIT_INVALID
}

fn say(catalog: &Catalog, key: &str, args: &[(&str, &str)]) -> String {
    let filled: BTreeMap<String, String> = args
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    let mut text = catalog.text(key);
    for (name, value) in filled {
        let placeholder = format!("{{{name}}}");
        while text.contains(&placeholder) {
            text = text.replacen(&placeholder, &value, 1);
        }
    }
    text
}

struct Options {
    json: bool,
    file: Option<String>,
    out: Option<String>,
    dir: Option<String>,
    positionals: Vec<String>,
}

fn parse_options(
    catalog: &Catalog,
    args: &[String],
    err: &mut dyn Write,
    values: &[&str],
) -> Result<Options, i32> {
    let mut options = Options {
        json: false,
        file: None,
        out: None,
        dir: None,
        positionals: Vec::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let argument = &args[index];
        if let Some(name) = argument.strip_prefix("--") {
            let (name, inline) = match name.split_once('=') {
                Some((head, tail)) => (head, Some(tail.to_string())),
                None => (name, None),
            };
            let had_inline = inline.is_some();
            if name == "json" && !values.contains(&"json") {
                options.json = true;
                index += 1;
                continue;
            }
            if !values.contains(&name) {
                let _ = writeln!(
                    err,
                    "{}",
                    say(
                        catalog,
                        "themes.cli.unknown-option",
                        &[("option", &format!("--{name}"))]
                    )
                );
                return Err(EXIT_INVALID);
            }
            let value = match inline {
                Some(found) => found,
                None => {
                    let Some(found) = args.get(index + 1) else {
                        let _ = writeln!(
                            err,
                            "{}",
                            say(
                                catalog,
                                "themes.cli.missing-value",
                                &[("option", &format!("--{name}"))]
                            )
                        );
                        return Err(EXIT_INVALID);
                    };
                    found.clone()
                }
            };
            match name {
                "file" => options.file = Some(value),
                "out" => options.out = Some(value),
                "dir" => options.dir = Some(value),
                _ => {}
            }
            index += if had_inline { 1 } else { 2 };
            continue;
        }
        options.positionals.push(argument.clone());
        index += 1;
    }
    Ok(options)
}

fn render_one(catalog: &Catalog, problem: &Diagnostic, label: &str) -> String {
    let message = catalog.format_map(&problem.key, &problem.args);
    let place = match (&problem.line, &problem.field) {
        (Some(line), Some(field)) => format!("{label}:{line}: {field}: "),
        (Some(line), None) => format!("{label}:{line}: "),
        (None, Some(field)) => format!("{label}: {field}: "),
        (None, None) => format!("{label}: "),
    };
    let hint = match &problem.hint {
        Some(hint) => format!(" {}", catalog.text(hint)),
        None => String::new(),
    };
    format!(
        "{place}{severity}: {message} [{code}]{hint}",
        severity = problem.severity.name(),
        code = problem.code
    )
}

fn render_all(catalog: &Catalog, problems: &[Diagnostic], label: &str, err: &mut dyn Write) {
    for problem in problems {
        let _ = writeln!(err, "{}", render_one(catalog, problem, label));
    }
}

fn library_entry<'library>(
    catalog: &Catalog,
    library: &'library Library,
    name: &str,
    err: &mut dyn Write,
) -> Result<&'library crate::profiles::Entry, i32> {
    let Some(entry) = library.get(name) else {
        let _ = writeln!(
            err,
            "{}",
            say(catalog, "themes.cli.not-found", &[("name", name)])
        );
        return Err(EXIT_NOT_FOUND);
    };
    if !entry.is_valid() {
        render_all(catalog, &entry.problems, name, err);
        let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
        return Err(EXIT_INVALID);
    }
    Ok(entry)
}

fn flattened(
    catalog: &Catalog,
    library: &Library,
    name: &str,
    err: &mut dyn Write,
) -> Result<crate::preset::PresetDoc, i32> {
    match library.flatten(name) {
        Ok(doc) => Ok(doc),
        Err(problems) => {
            render_all(catalog, &problems, name, err);
            let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
            Err(EXIT_INVALID)
        }
    }
}

fn resolved_for(
    catalog: &Catalog,
    base: &Config,
    doc: &crate::preset::PresetDoc,
    label: &str,
    err: &mut dyn Write,
) -> Result<Resolved, i32> {
    match resolve(base, doc) {
        Ok(resolved) => Ok(resolved),
        Err(problems) => {
            render_all(catalog, &problems, label, err);
            let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
            Err(EXIT_INVALID)
        }
    }
}

fn base_config(env: &dyn Fn(&str) -> Option<String>, store: &Store) -> Config {
    if let Some(text) = store.resolved_text()
        && let Ok(config) = schema::parse(&text)
    {
        return config;
    }
    if let Some(path) = Config::user_path(env)
        && let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(config) = schema::parse(&text)
    {
        return config;
    }
    Config::default()
}

fn wallpaper_warning(resolved: &mut Resolved, env: &dyn Fn(&str) -> Option<String>, name: &str) {
    let Some(wallpaper) = resolved.tokens.wallpaper.clone() else {
        return;
    };
    let Some(store) = Store::open(env) else {
        return;
    };
    if store.theme_dir(name).join(&wallpaper.path).is_file() {
        return;
    }
    resolved.diagnostics.push(
        Diagnostic::warning(
            "resolve.wallpaper",
            "themes.resolve.wallpaper-missing",
            Some("wallpaper.path".to_string()),
            None,
        )
        .with("path", wallpaper.path),
    );
}

fn list(
    catalog: &Catalog,
    env: &dyn Fn(&str) -> Option<String>,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match parse_options(catalog, args, err, &[]) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let library = Library::load(env);
    let active = Store::open(env).and_then(|store| store.pointer());
    if options.json {
        let entries: Vec<serde_json::Value> = library
            .entries()
            .iter()
            .map(|entry| {
                serde_json::json!({
                    "name": entry.name,
                    "source": entry.source.name(),
                    "active": active.as_deref() == Some(entry.name.as_str()),
                    "valid": entry.is_valid(),
                })
            })
            .collect();
        let _ = writeln!(
            out,
            "{}",
            serde_json::to_string(&entries).unwrap_or_default()
        );
        return EXIT_OK;
    }
    for entry in library.entries() {
        let state = if entry.is_valid() { "valid" } else { "invalid" };
        let mark = if active.as_deref() == Some(entry.name.as_str()) {
            "active"
        } else {
            "-"
        };
        let _ = writeln!(
            out,
            "{} {} {} {}",
            entry.name,
            entry.source.name(),
            mark,
            state
        );
    }
    EXIT_OK
}

fn show(
    catalog: &Catalog,
    env: &dyn Fn(&str) -> Option<String>,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match parse_options(catalog, args, err, &[]) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let Some(name) = options.positionals.first() else {
        usage(catalog, err);
        return EXIT_INVALID;
    };
    let library = Library::load(env);
    let entry = match library_entry(catalog, &library, name, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let base = entry.doc.as_ref().and_then(|found| found.base.clone());
    let doc = match flattened(catalog, &library, name, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let tokens = match crate::preset::materialize(&doc) {
        Ok(found) => found,
        Err(problems) => {
            render_all(catalog, &problems, name, err);
            let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
            return EXIT_INVALID;
        }
    };
    if options.json {
        let document = serde_json::json!({
            "name": doc.name,
            "base": base,
            "tokens": tokens,
            "overrides": overrides_json(&doc.overrides),
        });
        let _ = writeln!(
            out,
            "{}",
            serde_json::to_string(&document).unwrap_or_default()
        );
        return EXIT_OK;
    }
    let _ = writeln!(out, "name: {}", doc.name.clone().unwrap_or_default());
    let _ = writeln!(
        out,
        "base: {}",
        base.clone().unwrap_or_else(|| "none".to_string())
    );
    let _ = writeln!(out, "colors:");
    for token in crate::tokens::COLOR_TOKENS {
        let _ = writeln!(
            out,
            "  {} {}",
            token,
            tokens
                .colors
                .get(token)
                .map(|found| found.hex())
                .unwrap_or_default()
        );
    }
    let _ = writeln!(
        out,
        "type: scale {:.2} family {} weight {}",
        tokens.typography.scale,
        tokens.typography.family.name(),
        tokens.typography.weight.name()
    );
    let _ = writeln!(
        out,
        "spacing: unit {} gaps {} outer-gaps {} panel-height {}",
        tokens.spacing.unit,
        tokens.spacing.gaps,
        tokens.spacing.outer_gaps,
        tokens.spacing.panel_height
    );
    let _ = writeln!(
        out,
        "shape: radius {} border-width {}",
        tokens.shape.radius, tokens.shape.border_width
    );
    let _ = writeln!(
        out,
        "motion: duration-ms {} allowed {} reduced {}",
        tokens.motion.duration_ms, tokens.motion.allowed, tokens.motion.reduced
    );
    match &tokens.wallpaper {
        Some(wallpaper) => {
            let _ = writeln!(
                out,
                "wallpaper: {} {}",
                wallpaper.path,
                wallpaper.mode.name()
            );
        }
        None => {
            let _ = writeln!(out, "wallpaper: none");
        }
    }
    let _ = writeln!(out, "overrides: {}", overrides_summary(&doc.overrides));
    EXIT_OK
}

fn preview(
    catalog: &Catalog,
    env: &dyn Fn(&str) -> Option<String>,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match parse_options(catalog, args, err, &["file"]) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let Some(name) = options.positionals.first() else {
        usage(catalog, err);
        return EXIT_INVALID;
    };
    let Some(file) = options.file.clone() else {
        let _ = writeln!(
            err,
            "{}",
            say(catalog, "themes.cli.missing-file", &[("option", "--file")])
        );
        return EXIT_INVALID;
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(found) => found,
        Err(_) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.cli.file-unreadable",
                    &[("path", file.as_str())]
                )
            );
            return EXIT_UNREADABLE;
        }
    };
    let base = match schema::parse(&text) {
        Ok(found) => found,
        Err(problems) => {
            let core = satuk::locale::Catalog::from_env(env);
            for problem in &problems {
                let _ = writeln!(err, "{}", problem.render(&core, &file));
            }
            let _ = writeln!(err, "{}", core.text("core.cli.invalid"));
            return EXIT_INVALID;
        }
    };
    let library = Library::load(env);
    if let Err(code) = library_entry(catalog, &library, name, err) {
        return code;
    }
    let doc = match flattened(catalog, &library, name, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let mut resolved = match resolved_for(catalog, &base, &doc, name, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    if Store::open(env).is_some()
        && library
            .get(name)
            .is_some_and(|entry| entry.source == Source::User)
    {
        wallpaper_warning(&mut resolved, env, name);
    }
    let failures = resolved
        .diagnostics
        .iter()
        .filter(|found| found.severity == satuk::diagnostic::Severity::Error)
        .cloned()
        .collect::<Vec<_>>();
    render_all(catalog, &resolved.diagnostics, name, err);
    if !failures.is_empty() {
        let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
        return EXIT_INVALID;
    }
    if options.json {
        let document = serde_json::json!({
            "theme": resolved.theme,
            "diagnostics": resolved.diagnostics,
            "config": resolved.config_text(),
        });
        let _ = writeln!(
            out,
            "{}",
            serde_json::to_string(&document).unwrap_or_default()
        );
        return EXIT_OK;
    }
    let _ = writeln!(out, "{}", resolved.config_text());
    EXIT_OK
}

fn apply(
    catalog: &Catalog,
    env: &dyn Fn(&str) -> Option<String>,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match parse_options(catalog, args, err, &[]) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let Some(name) = options.positionals.first() else {
        usage(catalog, err);
        return EXIT_INVALID;
    };
    let library = Library::load(env);
    if let Err(code) = library_entry(catalog, &library, name, err) {
        return code;
    }
    let Some(store) = Store::open(env) else {
        let _ = writeln!(
            err,
            "{}",
            say(
                catalog,
                "themes.cli.store-unavailable",
                &[(
                    "path",
                    crate::store::root(env)
                        .map(|found| found.display().to_string())
                        .unwrap_or_default()
                        .as_str()
                )]
            )
        );
        return EXIT_UNREADABLE;
    };
    let doc = match flattened(catalog, &library, name, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let base = base_config(env, &store);
    let mut resolved = match resolved_for(catalog, &base, &doc, name, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    if library
        .get(name)
        .is_some_and(|entry| entry.source == Source::User)
    {
        wallpaper_warning(&mut resolved, env, name);
    }
    let failures = resolved
        .diagnostics
        .iter()
        .filter(|found| found.severity == satuk::diagnostic::Severity::Error)
        .cloned()
        .collect::<Vec<_>>();
    if !failures.is_empty() {
        render_all(catalog, &failures, name, err);
        let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
        return EXIT_INVALID;
    }
    render_all(catalog, &resolved.diagnostics, name, err);
    match store.apply(name, &resolved, &base) {
        Ok(applied) => {
            let _ = writeln!(
                out,
                "{}",
                say(
                    catalog,
                    "themes.cli.applied",
                    &[
                        ("name", name.as_str()),
                        ("snapshot", applied.snapshot.as_str())
                    ]
                )
            );
            EXIT_OK
        }
        Err(StoreError::Invalid) => {
            let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
            EXIT_INVALID
        }
        Err(found) => {
            let _ = writeln!(err, "{}", found.message(catalog, store.root()));
            EXIT_UNREADABLE
        }
    }
}

fn rollback(
    catalog: &Catalog,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some(store) = Store::open(env) else {
        let _ = writeln!(err, "{}", catalog.text("themes.cli.no-snapshot"));
        return EXIT_NOT_FOUND;
    };
    match store.rollback() {
        Ok(snapshot) => {
            let _ = writeln!(
                out,
                "{}",
                say(
                    catalog,
                    "themes.cli.rolled-back",
                    &[
                        ("snapshot", snapshot.file.as_str()),
                        ("name", snapshot.theme.as_str())
                    ]
                )
            );
            EXIT_OK
        }
        Err(StoreError::Missing) => {
            let _ = writeln!(err, "{}", catalog.text("themes.cli.no-snapshot"));
            EXIT_NOT_FOUND
        }
        Err(StoreError::Invalid) => {
            let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
            EXIT_INVALID
        }
        Err(found) => {
            let _ = writeln!(err, "{}", found.message(catalog, store.root()));
            EXIT_UNREADABLE
        }
    }
}

fn reset(
    catalog: &Catalog,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match parse_options(catalog, &[], err, &[]) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let _ = options;
    let arguments = vec![DEFAULT.to_string()];
    let code = apply(catalog, env, &arguments, out, err);
    if code == EXIT_OK {
        let _ = writeln!(out, "{}", catalog.text("themes.cli.reset"));
    }
    code
}

fn export_command(
    catalog: &Catalog,
    env: &dyn Fn(&str) -> Option<String>,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match parse_options(catalog, args, err, &["out"]) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let Some(name) = options.positionals.first() else {
        usage(catalog, err);
        return EXIT_INVALID;
    };
    let Some(target) = options.out.clone() else {
        let _ = writeln!(
            err,
            "{}",
            say(catalog, "themes.cli.missing-file", &[("option", "--out")])
        );
        return EXIT_INVALID;
    };
    let library = Library::load(env);
    let entry = match library_entry(catalog, &library, name, err) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let theme_dir = match entry.source {
        Source::Builtin => None,
        Source::User => match Store::open(env) {
            Some(store) => Some(store.theme_dir(name)),
            None => {
                let _ = writeln!(
                    err,
                    "{}",
                    say(
                        catalog,
                        "themes.cli.file-unreadable",
                        &[("path", name.as_str())]
                    )
                );
                return EXIT_UNREADABLE;
            }
        },
    };
    let pack = match export::build(entry, theme_dir.as_deref()) {
        Ok(found) => found,
        Err(PackError::NotFound) => {
            let _ = writeln!(
                err,
                "{}",
                say(catalog, "themes.cli.not-found", &[("name", name.as_str())])
            );
            return EXIT_NOT_FOUND;
        }
        Err(PackError::Unreadable(path)) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.cli.file-unreadable",
                    &[("path", path.as_str())]
                )
            );
            return EXIT_UNREADABLE;
        }
        Err(PackError::Invalid) => {
            let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
            return EXIT_INVALID;
        }
    };
    match export::write_tar(&pack, Path::new(&target)) {
        Ok(()) => {
            let _ = writeln!(
                out,
                "{}",
                say(catalog, "themes.cli.exported", &[("path", target.as_str())])
            );
            EXIT_OK
        }
        Err(_) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.cli.store-unavailable",
                    &[("path", target.as_str())]
                )
            );
            EXIT_UNREADABLE
        }
    }
}

fn import_command(
    catalog: &Catalog,
    _env: &dyn Fn(&str) -> Option<String>,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let options = match parse_options(catalog, args, err, &["dir"]) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let Some(archive) = options.positionals.first() else {
        usage(catalog, err);
        return EXIT_INVALID;
    };
    let Some(dir) = options.dir.clone() else {
        let _ = writeln!(
            err,
            "{}",
            say(catalog, "themes.cli.missing-file", &[("option", "--dir")])
        );
        return EXIT_INVALID;
    };
    match import::import(Path::new(archive), Path::new(&dir)) {
        Ok(found) => {
            let _ = writeln!(
                out,
                "{}",
                say(
                    catalog,
                    "themes.cli.imported",
                    &[
                        ("name", found.name.as_str()),
                        ("path", found.path.display().to_string().as_str())
                    ]
                )
            );
            EXIT_OK
        }
        Err(ImportError::TooLarge(size)) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.pack.too-large",
                    &[
                        ("size", size.to_string().as_str()),
                        ("limit", import::MAX_PACK_BYTES.to_string().as_str())
                    ]
                )
            );
            EXIT_INVALID
        }
        Err(ImportError::TooMany(count)) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.pack.entries",
                    &[
                        ("count", count.to_string().as_str()),
                        ("limit", import::MAX_ENTRIES.to_string().as_str())
                    ]
                )
            );
            EXIT_INVALID
        }
        Err(ImportError::UnsafePath(entry)) => {
            let _ = writeln!(
                err,
                "{}",
                say(catalog, "themes.pack.path", &[("entry", entry.as_str())])
            );
            EXIT_INVALID
        }
        Err(ImportError::NotRegular(entry)) => {
            let _ = writeln!(
                err,
                "{}",
                say(catalog, "themes.pack.kind", &[("entry", entry.as_str())])
            );
            EXIT_INVALID
        }
        Err(ImportError::Checksum(entry)) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.pack.checksum",
                    &[("entry", entry.as_str())]
                )
            );
            EXIT_INVALID
        }
        Err(ImportError::MissingSums) => {
            let _ = writeln!(err, "{}", catalog.text("themes.pack.sums"));
            EXIT_INVALID
        }
        Err(ImportError::MissingTheme) => {
            let _ = writeln!(err, "{}", catalog.text("themes.pack.theme"));
            EXIT_INVALID
        }
        Err(ImportError::Invalid) => {
            let _ = writeln!(err, "{}", catalog.text("themes.cli.invalid"));
            EXIT_INVALID
        }
        Err(ImportError::Exists(path)) => {
            let _ = writeln!(
                err,
                "{}",
                say(catalog, "themes.pack.exists", &[("path", path.as_str())])
            );
            EXIT_INVALID
        }
        Err(ImportError::Unreadable(path)) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.cli.file-unreadable",
                    &[("path", path.as_str())]
                )
            );
            EXIT_UNREADABLE
        }
        Err(ImportError::Unavailable) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.cli.store-unavailable",
                    &[("path", dir.as_str())]
                )
            );
            EXIT_UNREADABLE
        }
        Err(ImportError::NotFound) => {
            let _ = writeln!(
                err,
                "{}",
                say(
                    catalog,
                    "themes.cli.not-found",
                    &[("name", archive.as_str())]
                )
            );
            EXIT_NOT_FOUND
        }
    }
}

fn overrides_json(overrides: &crate::preset::Overrides) -> serde_json::Value {
    serde_json::json!({
        "layout": overrides.layout.map(|found| found.name()),
        "profile": overrides.profile.map(|found| found.name()),
        "gaps": overrides.gaps,
        "radius": overrides.radius,
        "motion": overrides.motion.map(|found| found.name()),
        "blur": overrides.blur,
        "shadows": overrides.shadows,
    })
}

fn overrides_summary(overrides: &crate::preset::Overrides) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(found) = overrides.layout {
        parts.push(format!("layout={}", found.name()));
    }
    if let Some(found) = overrides.profile {
        parts.push(format!("profile={}", found.name()));
    }
    if let Some(found) = overrides.gaps {
        parts.push(format!("gaps={found}"));
    }
    if let Some(found) = overrides.radius {
        parts.push(format!("radius={found}"));
    }
    if let Some(found) = overrides.motion {
        parts.push(format!("motion={}", found.name()));
    }
    if let Some(found) = overrides.blur {
        parts.push(format!("blur={found}"));
    }
    if let Some(found) = overrides.shadows {
        parts.push(format!("shadows={found}"));
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(" ")
    }
}
