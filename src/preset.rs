use std::collections::BTreeMap;
use std::ops::Range;

use satuk::config::{
    MAX_DURATION_MS, MAX_GAPS, MAX_OUTER, MAX_PANEL_HEIGHT, MAX_RADIUS, MIN_PANEL_HEIGHT, Motion,
    Profile,
};
use satuk::diagnostic::{Diagnostic, Diagnostics};
use satuk::layout::LayoutMode;
use toml_edit::{Document, Item, Table, Value};

use crate::tokens::{
    COLOR_TOKENS, Color, Colors, FAMILIES, Family, MAX_BORDER, MAX_SCALE, MAX_UNIT, MIN_SCALE,
    MIN_TEXT_CONTRAST, MIN_UNIT, MotionLimits, Shape, Spacing, Tokens, Typography, WALLPAPER_MODES,
    WEIGHTS, Wallpaper, WallpaperMode, Weight, wallpaper_path_ok, wallpaper_rejected_part,
};

pub const SCHEMA: u32 = 1;
pub const MAX_NAME: usize = 32;

const LAYOUTS: &str = "floating, master, split, hybrid";
const PROFILES: &str = "minimal, balanced, expressive";
const MOTIONS: &str = "none, system, full";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides {
    pub layout: Option<LayoutMode>,
    pub profile: Option<Profile>,
    pub gaps: Option<i32>,
    pub radius: Option<i32>,
    pub motion: Option<Motion>,
    pub blur: Option<bool>,
    pub shadows: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PresetDoc {
    pub name: Option<String>,
    pub base: Option<String>,
    pub colors: BTreeMap<String, Color>,
    pub typography: Option<Typography>,
    pub spacing: Option<Spacing>,
    pub shape: Option<Shape>,
    pub motion: Option<MotionLimits>,
    pub wallpaper: Option<Wallpaper>,
    pub overrides: Overrides,
    lines: BTreeMap<String, u32>,
}

impl PresetDoc {
    pub fn section_line(&self, section: &str) -> Option<u32> {
        self.lines.get(section).copied()
    }
}

pub fn parse(text: &str) -> Result<PresetDoc, Diagnostics> {
    let document = match Document::parse(text) {
        Ok(document) => document,
        Err(error) => {
            let line = error.span().map(|span| line_at(text, span.start));
            return Err(vec![
                Diagnostic::error("preset.syntax", "themes.preset.syntax", None, line)
                    .with("error", error.message()),
            ]);
        }
    };
    let mut state = State {
        source: text,
        doc: PresetDoc::default(),
        problems: Vec::new(),
        schema_seen: false,
    };
    let root = document.as_table();
    for (key, item) in root.iter() {
        match key {
            "schema" => {
                state.schema_seen = true;
                schema(&mut state, item);
            }
            "theme" => theme(&mut state, item),
            "colors" => colors(&mut state, item),
            "type" => typography(&mut state, item),
            "spacing" => spacing(&mut state, item),
            "shape" => shape(&mut state, item),
            "motion" => motion(&mut state, item),
            "wallpaper" => wallpaper(&mut state, item),
            "overrides" => overrides(&mut state, item),
            other => {
                let line = root
                    .get_key_value(other)
                    .and_then(|(found, _)| key_line(text, found));
                state.fail(
                    Diagnostic::error(
                        "preset.unknown-section",
                        "themes.preset.unknown-section",
                        Some(other.to_string()),
                        line,
                    )
                    .with("section", other),
                );
            }
        }
    }
    if state.doc.name.is_none() && state.problems.is_empty() {
        let line = root
            .get_key_value("theme")
            .and_then(|(found, _)| key_line(text, found));
        state.fail(
            Diagnostic::error(
                "preset.missing",
                "themes.token.missing",
                Some("theme.name".to_string()),
                line,
            )
            .with("field", "theme.name"),
        );
    }
    if !state.schema_seen && state.problems.is_empty() {
        let line = root
            .get_key_value("schema")
            .and_then(|(found, _)| key_line(text, found));
        state.fail(
            Diagnostic::error(
                "preset.missing",
                "themes.token.missing",
                Some("schema".to_string()),
                line,
            )
            .with("field", "schema"),
        );
    }
    if state.problems.is_empty() {
        Ok(state.doc)
    } else {
        Err(state.problems)
    }
}

pub fn valid_name(text: &str) -> bool {
    (1..=MAX_NAME).contains(&text.chars().count())
        && text
            .chars()
            .all(|found| found.is_ascii_lowercase() || found.is_ascii_digit() || found == '-')
}

pub fn flatten(
    doc: &PresetDoc,
    lookup: impl Fn(&str) -> Option<PresetDoc>,
) -> Result<PresetDoc, Diagnostics> {
    let Some(base_name) = doc.base.clone() else {
        return Ok(doc.clone());
    };
    if doc.name.as_deref() == Some(base_name.as_str()) {
        return Err(vec![
            Diagnostic::error(
                "theme.self",
                "themes.theme.self",
                Some("theme.base".to_string()),
                doc.section_line("theme"),
            )
            .with("name", base_name),
        ]);
    }
    let Some(parent) = lookup(&base_name) else {
        return Err(vec![
            Diagnostic::error(
                "theme.base",
                "themes.theme.missing-base",
                Some("theme.base".to_string()),
                doc.section_line("theme"),
            )
            .with("name", base_name),
        ]);
    };
    if parent.base.is_some() {
        return Err(vec![
            Diagnostic::error(
                "theme.depth",
                "themes.theme.depth",
                Some("theme.base".to_string()),
                doc.section_line("theme"),
            )
            .with(
                "name",
                parent.name.clone().unwrap_or_else(|| base_name.clone()),
            ),
        ]);
    }
    Ok(merge(doc, &parent))
}

pub fn merge(child: &PresetDoc, parent: &PresetDoc) -> PresetDoc {
    let mut colors = parent.colors.clone();
    for (token, found) in &child.colors {
        colors.insert(token.clone(), *found);
    }
    let mut lines = parent.lines.clone();
    for (section, line) in &child.lines {
        lines.insert(section.clone(), *line);
    }
    let mut overrides = parent.overrides.clone();
    if child.overrides.layout.is_some() {
        overrides.layout = child.overrides.layout;
    }
    if child.overrides.profile.is_some() {
        overrides.profile = child.overrides.profile;
    }
    if child.overrides.gaps.is_some() {
        overrides.gaps = child.overrides.gaps;
    }
    if child.overrides.radius.is_some() {
        overrides.radius = child.overrides.radius;
    }
    if child.overrides.motion.is_some() {
        overrides.motion = child.overrides.motion;
    }
    if child.overrides.blur.is_some() {
        overrides.blur = child.overrides.blur;
    }
    if child.overrides.shadows.is_some() {
        overrides.shadows = child.overrides.shadows;
    }
    PresetDoc {
        name: child.name.clone(),
        base: None,
        colors,
        typography: child.typography.or(parent.typography),
        spacing: child.spacing.or(parent.spacing),
        shape: child.shape.or(parent.shape),
        motion: child.motion.or(parent.motion),
        wallpaper: child.wallpaper.clone().or(parent.wallpaper.clone()),
        overrides,
        lines,
    }
}

pub fn materialize(doc: &PresetDoc) -> Result<Tokens, Diagnostics> {
    let mut problems: Diagnostics = Vec::new();
    {
        let mut miss = |field: String, line: Option<u32>| {
            problems.push(
                Diagnostic::error(
                    "preset.missing",
                    "themes.token.missing",
                    Some(field.clone()),
                    line,
                )
                .with("field", field),
            );
        };
        for token in COLOR_TOKENS {
            if !doc.colors.contains_key(token) {
                miss(format!("colors.{token}"), doc.section_line("colors"));
            }
        }
        let absent = [
            (
                "type.scale",
                doc.typography.is_none(),
                doc.section_line("type"),
            ),
            (
                "type.family",
                doc.typography.is_none(),
                doc.section_line("type"),
            ),
            (
                "type.weight",
                doc.typography.is_none(),
                doc.section_line("type"),
            ),
            (
                "spacing.unit",
                doc.spacing.is_none(),
                doc.section_line("spacing"),
            ),
            (
                "spacing.gaps",
                doc.spacing.is_none(),
                doc.section_line("spacing"),
            ),
            (
                "spacing.outer-gaps",
                doc.spacing.is_none(),
                doc.section_line("spacing"),
            ),
            (
                "spacing.panel-height",
                doc.spacing.is_none(),
                doc.section_line("spacing"),
            ),
            (
                "shape.radius",
                doc.shape.is_none(),
                doc.section_line("shape"),
            ),
            (
                "shape.border-width",
                doc.shape.is_none(),
                doc.section_line("shape"),
            ),
            (
                "motion.duration-ms",
                doc.motion.is_none(),
                doc.section_line("motion"),
            ),
            (
                "motion.allowed",
                doc.motion.is_none(),
                doc.section_line("motion"),
            ),
            (
                "motion.reduced",
                doc.motion.is_none(),
                doc.section_line("motion"),
            ),
        ];
        for (field, missing, line) in absent {
            if missing {
                miss(field.to_string(), line);
            }
        }
    }
    let (Some(typography), Some(spacing), Some(shape), Some(motion)) =
        (doc.typography, doc.spacing, doc.shape, doc.motion)
    else {
        return Err(problems);
    };
    if COLOR_TOKENS
        .iter()
        .any(|token| !doc.colors.contains_key(*token))
    {
        return Err(problems);
    }
    let colors = Colors {
        background: doc.colors["background"],
        surface: doc.colors["surface"],
        text: doc.colors["text"],
        text_muted: doc.colors["text-muted"],
        accent: doc.colors["accent"],
        accent_text: doc.colors["accent-text"],
        border: doc.colors["border"],
        focus: doc.colors["focus"],
        danger: doc.colors["danger"],
    };
    Ok(Tokens {
        colors,
        typography,
        spacing,
        shape,
        motion,
        wallpaper: doc.wallpaper.clone(),
    })
}

pub fn contrast_problems(colors: &Colors) -> Diagnostics {
    let mut problems = Vec::new();
    let pairs = [
        (
            "text",
            "background",
            colors.text,
            colors.background,
            MIN_TEXT_CONTRAST,
        ),
        (
            "accent-text",
            "accent",
            colors.accent_text,
            colors.accent,
            MIN_TEXT_CONTRAST,
        ),
        (
            "focus",
            "background",
            colors.focus,
            colors.background,
            crate::tokens::MIN_FOCUS_CONTRAST,
        ),
    ];
    for (first, second, one, two, minimum) in pairs {
        let ratio = crate::tokens::contrast_ratio(&one, &two);
        if ratio + f64::EPSILON < minimum {
            problems.push(
                Diagnostic::error(
                    "colors.contrast",
                    "themes.colors.contrast",
                    Some(format!("colors.{first}")),
                    None,
                )
                .with("first", first)
                .with("second", second)
                .with("ratio", format!("{ratio:.2}"))
                .with("minimum", format!("{minimum:.1}")),
            );
        }
    }
    problems
}

struct State<'a> {
    source: &'a str,
    doc: PresetDoc,
    problems: Diagnostics,
    schema_seen: bool,
}

impl State<'_> {
    fn fail(&mut self, diagnostic: Diagnostic) {
        self.problems.push(diagnostic);
    }

    fn wrong_type(&mut self, field: &str, item: &Item, key: &str) {
        let line = item_line(self.source, item);
        self.fail(Diagnostic::error(
            "preset.type",
            key,
            Some(field.to_string()),
            line,
        ));
    }

    fn want_text<'a>(&mut self, item: &'a Item, field: &str) -> Option<&'a str> {
        let text = item.as_value().and_then(Value::as_str);
        if text.is_none() {
            self.wrong_type(field, item, "themes.preset.type-text");
        }
        text
    }

    fn want_flag(&mut self, item: &Item, field: &str) -> Option<bool> {
        let found = item.as_value().and_then(Value::as_bool);
        if found.is_none() {
            self.wrong_type(field, item, "themes.preset.type-boolean");
        }
        found
    }

    fn want_integer(&mut self, item: &Item, field: &str) -> Option<i64> {
        let found = item.as_value().and_then(Value::as_integer);
        if found.is_none() {
            self.wrong_type(field, item, "themes.preset.type-integer");
        }
        found
    }

    fn want_number(&mut self, item: &Item, field: &str) -> Option<f64> {
        let found = item.as_value().and_then(|value| {
            value
                .as_float()
                .or_else(|| value.as_integer().map(|found| found as f64))
        });
        if found.is_none() {
            self.wrong_type(field, item, "themes.preset.type-number");
        }
        found
    }

    fn bounded(&mut self, item: &Item, field: &str, minimum: i64, maximum: i64) -> Option<i64> {
        let found = self.want_integer(item, field)?;
        if found < minimum || found > maximum {
            let line = item_line(self.source, item);
            self.fail(
                Diagnostic::error(
                    "preset.range",
                    "themes.preset.range",
                    Some(field.to_string()),
                    line,
                )
                .with("min", minimum)
                .with("max", maximum),
            );
            return None;
        }
        Some(found)
    }

    fn want_choice<T>(
        &mut self,
        item: &Item,
        field: &str,
        parse: fn(&str) -> Option<T>,
        values: &str,
    ) -> Option<T> {
        let text = self.want_text(item, field)?;
        let found = parse(text);
        if found.is_none() {
            let line = item_line(self.source, item);
            self.fail(
                Diagnostic::error(
                    "preset.enum",
                    "themes.preset.enum",
                    Some(field.to_string()),
                    line,
                )
                .with("values", values),
            );
        }
        found
    }

    fn unknown_key(&mut self, table: &Table, key: &str, field: &str) {
        let line = table
            .get_key_value(key)
            .and_then(|(found, _)| key_line(self.source, found));
        self.fail(Diagnostic::error(
            "preset.unknown-key",
            "themes.preset.unknown-key",
            Some(field.to_string()),
            line,
        ));
    }

    fn mark(&mut self, section: &str, item: &Item) {
        if let Some(line) = item_line(self.source, item) {
            self.doc.lines.insert(section.to_string(), line);
        }
    }
}

fn schema(state: &mut State, item: &Item) {
    match item.as_value().and_then(Value::as_integer) {
        Some(found) if found == i64::from(SCHEMA) => {}
        Some(found) => {
            let line = item_line(state.source, item);
            state.fail(
                Diagnostic::error(
                    "preset.version",
                    "themes.preset.version",
                    Some("schema".to_string()),
                    line,
                )
                .with("version", found),
            );
        }
        None => state.wrong_type("schema", item, "themes.preset.type-integer"),
    }
}

fn theme(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("theme", item, "themes.preset.type-table");
        return;
    };
    state.mark("theme", item);
    for (key, entry) in table.iter() {
        let field = format!("theme.{key}");
        match key {
            "name" => {
                if let Some(found) = state.want_text(entry, &field) {
                    if valid_name(found) {
                        state.doc.name = Some(found.to_string());
                    } else {
                        let line = item_line(state.source, entry);
                        state.fail(Diagnostic::error(
                            "theme.name",
                            "themes.theme.name",
                            Some(field.clone()),
                            line,
                        ));
                    }
                }
            }
            "base" => {
                if let Some(found) = state.want_text(entry, &field) {
                    if valid_name(found) {
                        state.doc.base = Some(found.to_string());
                    } else {
                        let line = item_line(state.source, entry);
                        state.fail(Diagnostic::error(
                            "theme.name",
                            "themes.theme.name",
                            Some(field.clone()),
                            line,
                        ));
                    }
                }
            }
            other => state.unknown_key(table, other, &field),
        }
    }
}

fn colors(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("colors", item, "themes.preset.type-table");
        return;
    };
    state.mark("colors", item);
    for (key, entry) in table.iter() {
        let field = format!("colors.{key}");
        if !COLOR_TOKENS.contains(&key) {
            state.unknown_key(table, key, &field);
            continue;
        }
        if let Some(text) = state.want_text(entry, &field) {
            match Color::parse(text) {
                Some(found) => {
                    state.doc.colors.insert(key.to_string(), found);
                }
                None => {
                    let line = item_line(state.source, entry);
                    state.fail(
                        Diagnostic::error(
                            "colors.format",
                            "themes.colors.format",
                            Some(field.clone()),
                            line,
                        )
                        .with("token", key),
                    );
                }
            }
        }
    }
}

fn typography(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("type", item, "themes.preset.type-table");
        return;
    };
    state.mark("type", item);
    let mut scale = None;
    let mut family = None;
    let mut weight = None;
    for (key, entry) in table.iter() {
        let field = format!("type.{key}");
        match key {
            "scale" => {
                if let Some(found) = state.want_number(entry, &field) {
                    if (MIN_SCALE..=MAX_SCALE).contains(&found) {
                        scale = Some(found);
                    } else {
                        let line = item_line(state.source, entry);
                        state.fail(
                            Diagnostic::error(
                                "preset.range",
                                "themes.preset.range",
                                Some(field.clone()),
                                line,
                            )
                            .with("min", MIN_SCALE)
                            .with("max", MAX_SCALE),
                        );
                    }
                }
            }
            "family" => {
                family = state.want_choice(entry, &field, Family::parse, &FAMILIES.join(", "));
            }
            "weight" => {
                weight = state.want_choice(entry, &field, Weight::parse, &WEIGHTS.join(", "));
            }
            other => state.unknown_key(table, other, &field),
        }
    }
    if let (Some(scale), Some(family), Some(weight)) = (scale, family, weight) {
        state.doc.typography = Some(Typography {
            scale,
            family,
            weight,
        });
    }
}

fn spacing(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("spacing", item, "themes.preset.type-table");
        return;
    };
    state.mark("spacing", item);
    let mut unit = None;
    let mut gaps = None;
    let mut outer = None;
    let mut height = None;
    for (key, entry) in table.iter() {
        let field = format!("spacing.{key}");
        match key {
            "unit" => {
                unit = state
                    .bounded(entry, &field, MIN_UNIT, MAX_UNIT)
                    .map(|found| found as u32);
            }
            "gaps" => {
                gaps = state
                    .bounded(entry, &field, 0, i64::from(MAX_GAPS))
                    .map(|found| found as i32);
            }
            "outer-gaps" => {
                outer = state
                    .bounded(entry, &field, 0, i64::from(MAX_OUTER))
                    .map(|found| found as i32);
            }
            "panel-height" => {
                height = state
                    .bounded(
                        entry,
                        &field,
                        i64::from(MIN_PANEL_HEIGHT),
                        i64::from(MAX_PANEL_HEIGHT),
                    )
                    .map(|found| found as u32);
            }
            other => state.unknown_key(table, other, &field),
        }
    }
    if let (Some(unit), Some(gaps), Some(outer), Some(height)) = (unit, gaps, outer, height) {
        state.doc.spacing = Some(Spacing {
            unit,
            gaps,
            outer_gaps: outer,
            panel_height: height,
        });
    }
}

fn shape(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("shape", item, "themes.preset.type-table");
        return;
    };
    state.mark("shape", item);
    let mut radius = None;
    let mut border = None;
    for (key, entry) in table.iter() {
        let field = format!("shape.{key}");
        match key {
            "radius" => {
                radius = state
                    .bounded(entry, &field, 0, i64::from(MAX_RADIUS))
                    .map(|found| found as i32);
            }
            "border-width" => {
                border = state
                    .bounded(entry, &field, 0, MAX_BORDER)
                    .map(|found| found as i32);
            }
            other => state.unknown_key(table, other, &field),
        }
    }
    if let (Some(radius), Some(border)) = (radius, border) {
        state.doc.shape = Some(Shape {
            radius,
            border_width: border,
        });
    }
}

fn motion(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("motion", item, "themes.preset.type-table");
        return;
    };
    state.mark("motion", item);
    let mut duration = None;
    let mut allowed = None;
    let mut reduced = None;
    for (key, entry) in table.iter() {
        let field = format!("motion.{key}");
        match key {
            "duration-ms" => {
                duration = state
                    .bounded(entry, &field, 0, i64::from(MAX_DURATION_MS))
                    .map(|found| found as u32);
            }
            "allowed" => allowed = state.want_flag(entry, &field),
            "reduced" => reduced = state.want_flag(entry, &field),
            other => state.unknown_key(table, other, &field),
        }
    }
    if let (Some(duration), Some(allowed), Some(reduced)) = (duration, allowed, reduced) {
        state.doc.motion = Some(MotionLimits {
            duration_ms: duration,
            allowed,
            reduced,
        });
    }
}

fn wallpaper(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("wallpaper", item, "themes.preset.type-table");
        return;
    };
    state.mark("wallpaper", item);
    let mut path: Option<String> = None;
    let mut mode = WallpaperMode::Scaled;
    let mut seen_mode = false;
    for (key, entry) in table.iter() {
        let field = format!("wallpaper.{key}");
        match key {
            "path" => {
                if let Some(found) = state.want_text(entry, &field) {
                    if wallpaper_path_ok(found) {
                        path = Some(found.to_string());
                    } else {
                        let line = item_line(state.source, entry);
                        state.fail(
                            Diagnostic::error(
                                "wallpaper.path",
                                "themes.wallpaper.path",
                                Some(field.clone()),
                                line,
                            )
                            .with("part", wallpaper_rejected_part(found)),
                        );
                    }
                }
            }
            "mode" => {
                if let Some(found) = state.want_choice(
                    entry,
                    &field,
                    WallpaperMode::parse,
                    &WALLPAPER_MODES.join(", "),
                ) {
                    mode = found;
                    seen_mode = true;
                }
            }
            other => state.unknown_key(table, other, &field),
        }
    }
    if let Some(found) = path {
        state.doc.wallpaper = Some(Wallpaper {
            path: found,
            mode: if seen_mode {
                mode
            } else {
                WallpaperMode::Scaled
            },
        });
    }
}

fn overrides(state: &mut State, item: &Item) {
    let Some(table) = item.as_table() else {
        state.wrong_type("overrides", item, "themes.preset.type-table");
        return;
    };
    state.mark("overrides", item);
    for (key, entry) in table.iter() {
        let field = format!("overrides.{key}");
        match key {
            "layout" => {
                state.doc.overrides.layout =
                    state.want_choice(entry, &field, LayoutMode::parse, LAYOUTS);
            }
            "profile" => {
                state.doc.overrides.profile =
                    state.want_choice(entry, &field, Profile::parse, PROFILES);
            }
            "gaps" => {
                state.doc.overrides.gaps = state
                    .bounded(entry, &field, 0, i64::from(MAX_GAPS))
                    .map(|found| found as i32);
            }
            "radius" => {
                state.doc.overrides.radius = state
                    .bounded(entry, &field, 0, i64::from(MAX_RADIUS))
                    .map(|found| found as i32);
            }
            "motion" => {
                state.doc.overrides.motion =
                    state.want_choice(entry, &field, Motion::parse, MOTIONS);
            }
            "blur" => state.doc.overrides.blur = state.want_flag(entry, &field),
            "shadows" => state.doc.overrides.shadows = state.want_flag(entry, &field),
            other => state.unknown_key(table, other, &field),
        }
    }
}

fn line_at(source: &str, offset: usize) -> u32 {
    let bound = offset.min(source.len());
    let mut line = 1;
    for byte in &source.as_bytes()[..bound] {
        if *byte == b'\n' {
            line += 1;
        }
    }
    line
}

fn span_line(source: &str, span: Option<Range<usize>>) -> Option<u32> {
    span.map(|found| line_at(source, found.start))
}

fn item_line(source: &str, item: &Item) -> Option<u32> {
    span_line(source, item.span())
}

fn key_line(source: &str, key: &toml_edit::Key) -> Option<u32> {
    span_line(source, key.span())
}
