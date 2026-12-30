use satuk::config::{Config, Desktop, Effects, MAX_GAPS, MAX_RADIUS, Profile};
use satuk::diagnostic::{Diagnostic, Diagnostics};
use satuk::schema;

use crate::preset::{self, Overrides, PresetDoc};

#[derive(Clone, Debug)]
pub struct Resolved {
    pub theme: String,
    pub tokens: crate::tokens::Tokens,
    pub config: Config,
    pub diagnostics: Diagnostics,
}

impl Resolved {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|found| found.severity == satuk::diagnostic::Severity::Error)
    }

    pub fn config_text(&self) -> String {
        schema::to_toml(&self.config)
    }
}

pub fn resolve(base: &Config, doc: &PresetDoc) -> Result<Resolved, Diagnostics> {
    let tokens = preset::materialize(doc)?;
    let mut diagnostics = preset::contrast_problems(&tokens.colors);
    let mut config = base.clone();
    apply_overrides(&mut config, &doc.overrides, &mut diagnostics);
    config.desktop.theme = doc
        .name
        .clone()
        .unwrap_or_else(|| base.desktop.theme.clone());
    Ok(Resolved {
        theme: doc.name.clone().unwrap_or_default(),
        tokens,
        config,
        diagnostics,
    })
}

fn apply_overrides(config: &mut Config, overrides: &Overrides, diagnostics: &mut Diagnostics) {
    let defaults = Config::default();
    if let Some(found) = overrides.layout {
        if config.desktop.layout == Desktop::default().layout {
            config.desktop.layout = found;
        } else {
            ignored(diagnostics, "layout");
        }
    }
    if let Some(found) = overrides.profile {
        if config.desktop.profile == Profile::default() {
            config.desktop.profile = found;
        } else {
            ignored(diagnostics, "profile");
        }
    }
    if let Some(found) = overrides.gaps {
        if config.desktop.gaps == defaults.desktop.gaps && found <= MAX_GAPS {
            config.desktop.gaps = found;
        } else {
            ignored(diagnostics, "gaps");
        }
    }
    if let Some(found) = overrides.radius {
        if config.desktop.radius == defaults.desktop.radius && found <= MAX_RADIUS {
            config.desktop.radius = found;
        } else {
            ignored(diagnostics, "radius");
        }
    }
    if let Some(found) = overrides.motion {
        if config.effects.motion == Effects::default().motion {
            config.effects.motion = found;
        } else {
            ignored(diagnostics, "motion");
        }
    }
    if let Some(found) = overrides.blur {
        if config.effects.blur == Effects::default().blur {
            config.effects.blur = found;
        } else {
            ignored(diagnostics, "blur");
        }
    }
    if let Some(found) = overrides.shadows {
        if config.effects.shadows == Effects::default().shadows {
            config.effects.shadows = found;
        } else {
            ignored(diagnostics, "shadows");
        }
    }
}

fn ignored(diagnostics: &mut Diagnostics, field: &str) {
    diagnostics.push(
        Diagnostic::warning(
            "resolve.overrides",
            "themes.resolve.overrides",
            Some(format!("overrides.{field}")),
            None,
        )
        .with("field", field),
    );
}
