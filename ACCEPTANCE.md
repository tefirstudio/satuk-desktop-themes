## Purpose

Define a user-owned configuration and appearance ecosystem that can transform the same desktop between classic floating, keyboard-first tiling and a quiet hybrid. Visual identity is open. Existing SatukOS branding is optional and no rejected concept is an approved design.

## Implementation

1. Work with the core schema and provide versioned TOML presets with color tokens, typography, spacing, border widths, radii, panel alignment, launcher style, wallpaper references, focus indication and transition timing. Treat all theme resources as inert data.
2. Provide three independently usable presets: minimal with solid surfaces and no animation, balanced with quiet transitions and a configurable single panel, and expressive with optional effects under a measured frame budget. Keep keyboard behavior stable across purely visual changes.
3. Support preview, apply, export, import, reset and rollback without logging out. Preserve user overrides. Separate hardware-specific output IDs and private paths from portable exports. Resolve assets relative to a confined theme directory and bound file sizes.
4. Support system light and dark preferences, large type, high contrast and reduced motion. Test Turkish glyph coverage. Do not require custom fonts or network access. Use only assets with verified rights.
5. Defer an online gallery until local packs are reliable. Never run package scripts, fetch remote code, alter shell startup files or change keybindings on theme import.

## Acceptance

- Import and export a preset between two fresh accounts. Compare resolved tokens and verify there are no personal paths or device identifiers.
- Reject malformed, missing, oversized and unsafe resources. Verify rollback after interrupted writes and failed reload. Demonstrate all three presets on both backends with real screenshots.
- Record frame times and memory by profile. Confirm static backgrounds and unloaded widgets cause no continuous rendering.
