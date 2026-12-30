# Satuk Desktop Themes

[![Checks](https://github.com/tefirstudio/satuk-desktop-themes/actions/workflows/check.yml/badge.svg)](https://github.com/tefirstudio/satuk-desktop-themes/actions/workflows/check.yml)

Portable themes, configurable layouts and low-overhead visual profiles for Satuk Desktop.

**Stage** · The themes library and command line are ready to embed: versioned preset documents with bounded color, typography, spacing, shape and motion tokens, three independently usable presets, resolution into a core configuration overlay, and a store with preview, apply, rollback, reset, and import and export packs. No shell or renderer consumes the resolved tokens yet.

Define a user-owned configuration and appearance ecosystem that can transform the same desktop between classic floating, keyboard-first tiling and a quiet hybrid. Visual identity is open. Existing SatukOS branding is optional and no rejected concept is an approved design.

## The preset document

A preset is inert data: versioned TOML, schema version 1, validated whole before use. Unknown keys, wrong types and out-of-range values produce localized diagnostics with field and line, the same way the core configuration schema reports problems. The nine sections:

```toml
schema = 1

[theme]
name = "balanced"          # lowercase a-z, 0-9 and dash, 1 to 32 characters
base = "minimal"           # optional; exactly one level of inheritance

[colors]                   # nine named tokens, #rgb or #rrggbb
background = "#171922"
surface = "#20232e"
text = "#d5dae6"
text-muted = "#9aa2b5"
accent = "#7aa2f7"
accent-text = "#10131c"
border = "#3a4054"
focus = "#e0af68"
danger = "#f7768e"

[type]                     # scale 0.75 to 2.0, family from an allowlist, weight
scale = 1.0
family = "system"          # system, sans, serif, mono; resolved by the shell later
weight = "regular"         # regular, medium, bold

[spacing]                  # bounded like the core configuration
unit = 4                   # 2 to 16 px
gaps = 6                   # 0 to 256
outer-gaps = 8             # 0 to 128
panel-height = 32          # 8 to 512

[shape]
radius = 8                 # 0 to 64
border-width = 1           # 0 to 8

[motion]
duration-ms = 120          # 0 to 2000
allowed = true
reduced = false

[wallpaper]                # optional
path = "assets/wall.png"   # relative to the theme directory only
mode = "scaled"            # centered, scaled, tiled

[overrides]                # optional sparse suggestions over the desktop config
profile = "balanced"
gaps = 6
radius = 8
motion = "system"
blur = false
shadows = true
```

`[overrides]` may also suggest `layout` (floating, master, split, hybrid). Presets are data and are never executed.

## Contrast

Relative luminance follows the WCAG formula. Each channel is converted to a linear value: `c / 12.92` when `c <= 0.04045`, otherwise `((c + 0.055) / 1.055) ^ 2.4`, where `c` is the sRGB channel scaled to 0..1. Luminance is `0.2126 R + 0.7152 G + 0.0722 B`. The ratio between two colors is `(lighter + 0.05) / (darker + 0.05)`. Three pairs are checked: `text` on `background` and `accent-text` on `accent` must reach 4.5 to 1, `focus` on `background` must reach 3 to 1. A failing pair produces an error diagnostic carrying the measured ratio.

## Resolution

`resolve(base config, preset)` produces `Resolved { tokens, config, diagnostics }`:

- Theme tokens fill shell visuals only. The resolved configuration document never embeds colors, radii or wallpaper data.
- `[overrides]` are suggestions. A setting the user has explicitly chosen wins; explicitness is approximated by difference from the core default configuration. An ignored suggestion becomes a warning diagnostic naming the field.
- Inheritance merges child over parent: `[theme] base` names exactly one parent, cycles and deeper chains are diagnostics, and a missing parent is a diagnostic rather than a panic.
- Keybindings are never part of a preset. The resolved configuration carries `[bindings]` through from the base unchanged; switching presets cannot alter keyboard behavior, which tests assert.
- `Resolved::config_text()` emits a full core configuration document that round-trips through `satuk::schema::parse`.

## The three presets

`presets/minimal.toml`, `presets/balanced.toml` and `presets/expressive.toml` ship inside the binary. Minimal has flat surfaces, zero radius, motion disabled and high-contrast pairs. Balanced is the default: quiet motion at 120 ms, small radius, single panel height 32. Expressive allows motion up to 400 ms, larger radius and suggests blur. All three resolve with zero diagnostics, pass the contrast checks and are mutually distinct.

## The store

State lives under `$XDG_CONFIG_HOME/satuk-desktop/themes/`, or `$HOME/.config/satuk-desktop/themes/` when unset: `active` holds the pointer to the applied preset, `resolved.toml` holds the current resolved configuration document, `snapshots/<stamp>-<sequence>-<theme>.toml` holds at most five known-good copies, and each user theme is a directory `<name>/theme.toml` with its assets.

- `list [--json]` shows built-in and user presets and marks the active one.
- `show <name> [--json]` prints the tokens and suggestions of one preset.
- `preview <name> --file <config> [--json]` writes the resolved configuration document to stdout and touches nothing.
- `apply <name>` snapshots the current state, then writes the new resolved document and the pointer atomically (temporary file plus rename). A failed apply preserves the previous state and reports it.
- `rollback` restores the newest snapshot and removes it from the stack.
- `reset` returns to the built-in balanced preset.
- `export <name> --out <pack.tar>` writes an uncompressed tar with `theme.toml`, referenced wallpaper assets and a `SHA256SUMS` listing.
- `import <pack.tar> --dir <dir>` validates before touching anything, then copies the preset as inert data.

Packs use the system `tar` through a fixed argument list (`tar -c -f <out> -C <staging> <members>`, `tar -t -f <archive>`, `tar -x -f <archive> -C <dir>`); no shell is involved. Import rejects archives larger than 8 MiB in total, entries with absolute or `..` paths, symlink entries, more than 64 entries, missing or mismatching checksums, and names that collide with built-ins or reserved store files. Wallpaper paths are re-validated at apply time.

Exit codes: 0 ok, 1 invalid, 2 unreadable, 3 not found. Diagnostics render through the Turkish and English catalogs chosen from `LC_ALL`, `LC_MESSAGES`, `LANG` and `LANGUAGE` with English fallback. User themes must not reuse built-in names (`minimal`, `balanced`, `expressive`) or the reserved names `active`, `snapshots` and `resolved`.

## Start here

Read the [implementation scope and acceptance cases](ACCEPTANCE.md) and [desktop architecture](https://github.com/tefirstudio/satuk-desktop). Run `bash scripts/check.sh` at the repository root. It enforces formatting, lint, tests and release builds.

Changes belong in this repository. The [integrated source tree](https://github.com/tefirstudio/satuk-desktop/tree/main/components/themes) tracks the verified main revision.

## Not implemented

Live preview inside the shell, wallpaper rendering, shell-side rendering of tokens (the shell consumes `Resolved` later), light and dark preference tracking, large type and high contrast system flags, icon themes, cursor themes, GTK and Qt bridging, and an online gallery. Wallpapers referenced by a preset are copied but never rendered by this crate.

## Community

[Contributing](CONTRIBUTING.md) · [Conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [Issues](https://github.com/tefirstudio/satuk-desktop-themes/issues)

License pending. No open source license has been granted.
