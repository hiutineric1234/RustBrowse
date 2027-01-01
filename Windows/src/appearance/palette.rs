//! Semantic colors for native browser controls. Never applied to a document.
use super::{Material, Published};
use crate::paint::mix;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scheme {
    Sable,
    Windual,
    HighContrast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Palette {
    pub scheme: Scheme,
    pub material: Material,
    pub background: u32,
    pub surface: u32,
    pub accent: u32,
    pub secondary: u32,
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub glow: u32,
    pub shade: u32,
    pub rail: u32,
    pub card: u32,
    pub quiet: u32,
    pub selected: u32,
    pub hover: u32,
    pub on_accent: u32,
    pub primary: u32,
    pub on_selection: u32,
}

impl Default for Palette {
    fn default() -> Self {
        // Local colors that predate Windual. Local OLED and inactive text
        // variants are still resolved at draw time.
        Self {
            scheme: Scheme::Sable,
            material: Material::Regular,
            background: 0,
            surface: 0x121b20,
            accent: 0x9aefd1,
            secondary: 0xcbbdff,
            text: 0xf0f6f4,
            muted: 0xb5c7ce,
            border: 0x32444b,
            glow: 0x226358,
            shade: 0x42346c,
            rail: 0x060a0c,
            card: 0x121d23,
            quiet: 0x99acb4,
            selected: 0x183e34,
            hover: 0x2a414b,
            on_accent: 0x102219,
            primary: 0x9aefd1,
            on_selection: 0x9aefd1,
        }
    }
}

pub(crate) fn luminance(rgb: u32) -> f64 {
    // Contrast sampling repeatedly reads the same 8-bit values.
    static LINEAR: std::sync::OnceLock<[f64; 256]> = std::sync::OnceLock::new();
    let values = LINEAR.get_or_init(|| {
        std::array::from_fn(|i| {
            let n = i as f64 / 255.0;
            if n <= 0.04045 {
                n / 12.92
            } else {
                ((n + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    let channel = |v: u32| values[(v & 255) as usize];
    0.2126 * channel(rgb >> 16) + 0.7152 * channel(rgb >> 8) + 0.0722 * channel(rgb)
}

pub(crate) fn contrast(a: u32, b: u32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn readable(color: u32, background: u32) -> u32 {
    if contrast(color, background) >= 4.5 {
        return color;
    }
    // When repairing an unreadable custom color, leave extra contrast
    // for the small variation in light behind a translucent control.
    let opposite = if luminance(background) > 0.179 {
        0
    } else {
        0xffffff
    };
    for step in 1..=16 {
        let c = mix(color, opposite, step * 255 / 16);
        if contrast(c, background) >= 5.75 {
            return c;
        }
    }
    opposite
}

impl Palette {
    /// Hairlines separate navigation from content without outlining every control.
    pub(crate) fn rule(&self, surface: u32) -> u32 {
        if self.high() {
            self.border
        } else {
            mix(surface, self.border, 125)
        }
    }
    /// Keep the document highlight distinct from both hover and the rail,
    /// even if a synced palette supplies a very bright accent.
    pub(crate) fn tab_selected(&self, private: bool) -> u32 {
        if self.high() {
            return self.selected;
        }
        let tone = if private { self.secondary } else { self.accent };
        let selected = if private {
            mix(self.surface, tone, 44)
        } else {
            self.selected
        };
        for amount in [32, 18, 0] {
            let bg = mix(selected, tone, amount);
            if contrast(self.text, bg) >= 6.0 {
                return bg;
            }
        }
        self.surface
    }
    pub(crate) fn group_ink(&self, ink: u32, background: u32) -> u32 {
        if self.high() {
            return self.text;
        }
        readable(ink, background)
    }
    pub(crate) fn tab_detail(&self, background: u32) -> u32 {
        if self.high() {
            self.on_selection
        } else {
            readable(mix(self.muted, self.text, 90), background)
        }
    }
    pub(super) fn windual(s: &Published, oled: bool, effects: bool) -> Self {
        let background = if oled { 0 } else { s.background.0 };
        let surface = if oled {
            mix(0, s.surface.0, 78)
        } else {
            s.surface.0
        };
        let primary = s.accent.0;
        let text = readable(s.text.0, surface);
        let accent = readable(primary, surface);
        let secondary = readable(s.secondary.0, surface);
        let muted = readable(s.muted.0, surface);
        let selected = mix(surface, primary, 44);
        Self {
            scheme: Scheme::Windual,
            material: if s.glass && s.transparency && effects && !oled {
                s.material
            } else {
                Material::Solid
            },
            background,
            surface,
            primary,
            accent,
            secondary,
            text,
            muted,
            border: s.border.0,
            glow: s.glow.map_or(primary, |c| c.0),
            shade: s.shade.map_or(s.secondary.0, |c| c.0),
            rail: mix(background, surface, 87),
            card: surface,
            quiet: muted,
            selected,
            hover: mix(surface, s.secondary.0, 32),
            on_accent: readable(background, primary),
            on_selection: readable(accent, selected),
        }
    }

    pub(super) fn high_contrast(
        background: u32,
        text: u32,
        highlight: u32,
        highlight_text: u32,
    ) -> Self {
        Self {
            scheme: Scheme::HighContrast,
            material: Material::Solid,
            background,
            surface: background,
            primary: highlight,
            accent: text,
            secondary: text,
            text,
            muted: text,
            border: text,
            glow: background,
            shade: background,
            rail: background,
            card: background,
            quiet: text,
            selected: highlight,
            hover: background,
            on_accent: highlight_text,
            on_selection: highlight_text,
        }
    }
    pub fn glass(&self) -> bool {
        self.material != Material::Solid
    }
    pub fn native(&self) -> bool {
        self.scheme != Scheme::Sable
    }
    pub fn high(&self) -> bool {
        self.scheme == Scheme::HighContrast
    }
    pub fn or(&self, local: u32, themed: u32) -> u32 {
        if self.native() {
            themed
        } else {
            local
        }
    }
    pub fn surface_or(&self, local: u32) -> u32 {
        self.or(local, self.surface)
    }
    pub fn text_or(&self, local: u32) -> u32 {
        self.or(local, self.text)
    }
    pub fn muted_or(&self, local: u32) -> u32 {
        self.or(local, self.muted)
    }
    pub fn secondary_or(&self, local: u32) -> u32 {
        self.or(local, self.secondary)
    }
    pub fn on_selected(&self, local: u32) -> u32 {
        if self.high() {
            self.on_selection
        } else {
            local
        }
    }
    pub fn field(&self, oled: bool) -> u32 {
        self.surface_or(if oled { 0x121b20 } else { 0x202c37 })
    }
    pub fn dark(&self) -> bool {
        luminance(self.background) < 0.35
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dark_and_light_backgrounds_keep_controls_readable() {
        for bg in [0, 0x08172c, 0x727272, 0xeeeeee, 0xffffff] {
            for fg in [0, 0x08172c, 0x142d48, 0x777777, 0xffffff] {
                assert!(contrast(readable(fg, bg), bg) >= 4.5);
            }
        }
    }
    #[test]
    fn tab_markers_and_secondary_lines_keep_contrast() {
        for p in [
            Palette::default(),
            Palette {
                surface: 0xf6f6f6,
                selected: 0xabcdef,
                text: 0x101010,
                accent: 0x379afa,
                ..Palette::default()
            },
            Palette {
                accent: 0xffffff,
                selected: 0xededed,
                ..Palette::default()
            },
            Palette::high_contrast(0, 0xffffff, 0xffff00, 0),
        ] {
            for private in [true, false] {
                let bg = p.tab_selected(private);
                assert!(contrast(p.on_selected(p.text), bg) >= 6.);
                assert!(contrast(p.tab_detail(bg), bg) >= 4.5);
            }
            assert!(contrast(p.group_ink(p.surface, p.surface), p.surface) >= 4.5);
        }
    }
    #[test]
    fn high_contrast_uses_windows_highlight_and_disables_glass() {
        let p = Palette::high_contrast(0, 0xffffff, 0xffee00, 0);
        assert_eq!(p.selected, 0xffee00);
        assert_eq!(p.on_selected(0xffffff), 0);
        assert!(!p.glass());
    }
}
