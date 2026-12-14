#![forbid(unsafe_code)]
//! PyCentric-aligned theme palettes for `vigil-gpui`.
//!
//! Four enterprise observability themes: Light, Dark, WarmPaper, HighContrast (AAA).
//! All themes anchored to PyCentric Royal Violet (`#5B21B6`/`#7C3AED`).
//! WCAG AA/AAA contrast validation included.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    WarmPaper,
    HighContrast,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::WarmPaper => "WarmPaper",
            Self::HighContrast => "HighContrast",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::WarmPaper,
            Self::WarmPaper => Self::HighContrast,
            Self::HighContrast => Self::Light,
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            // Light theme - Daylight Ivory variant (WCAG AA compliant)
            Self::Light => ThemePalette {
                bg_base: 0xF8F7FC,
                bg_header: 0xFFFFFF,
                bg_surface: 0xFFFFFF,
                bg_card: 0xF3F1FA,
                bg_elevated: 0xEAE6F6,
                border_hairline: 0xD8D2EC,
                accent_primary: 0x5B21B6,
                accent_deep: 0x4C1D95,
                accent_soft_bg: 0xEDE9FE,
                text_primary: 0x0F172A,
                text_secondary: 0x334155,
                text_muted: 0x475569,
                text_on_accent: 0xFFFFFF,
                text_on_status: 0xFFFFFF,
                code_bg: 0xF1EFF9,
                code_text: 0x4C1D95,
                status_ok: 0x15803D,
                status_warn: 0xB45309,
                status_crit: 0xB91C1C,
                status_info: 0x0369A1,
            },
            // Dark theme - Obsidian variant (WCAG AA compliant)
            Self::Dark => ThemePalette {
                bg_base: 0x0B0F19,
                bg_header: 0x0E1322,
                bg_surface: 0x111827,
                bg_card: 0x161F33,
                bg_elevated: 0x1E293B,
                border_hairline: 0x232D45,
                accent_primary: 0x7C3AED,
                accent_deep: 0x5B21B6,
                accent_soft_bg: 0x241B4B,
                text_primary: 0xF8FAFC,
                text_secondary: 0xCBD5E1,
                text_muted: 0x94A3B8,
                text_on_accent: 0xFFFFFF,
                text_on_status: 0x0B0F19,
                code_bg: 0x070A12,
                code_text: 0xDDD6FE,
                status_ok: 0x22C55E,
                status_warn: 0xF59E0B,
                status_crit: 0xEF4444,
                status_info: 0x38BDF8,
            },
            // WarmPaper theme - Sepia/Ivory warm variant (WCAG AA compliant)
            Self::WarmPaper => ThemePalette {
                bg_base: 0xFDF8F3,
                bg_header: 0xFEF9F4,
                bg_surface: 0xFEF9F4,
                bg_card: 0xF5EDE3,
                bg_elevated: 0xEDE4D9,
                border_hairline: 0xD4C4B0,
                accent_primary: 0x5B21B6,
                accent_deep: 0x4C1D95,
                accent_soft_bg: 0xEDE9FE,
                text_primary: 0x1C1917,
                text_secondary: 0x44403C,
                text_muted: 0x78716C,
                text_on_accent: 0xFFFFFF,
                text_on_status: 0xFFFFFF,
                code_bg: 0xF5F0E8,
                code_text: 0x4C1D95,
                status_ok: 0x166534,
                status_warn: 0x854D0E,
                status_crit: 0x991B1B,
                status_info: 0x075985,
            },
            // HighContrast theme - AAA compliant (WCAG AAA)
            Self::HighContrast => ThemePalette {
                bg_base: 0x000000,
                bg_header: 0x000000,
                bg_surface: 0x0A0A0A,
                bg_card: 0x121212,
                bg_elevated: 0x1A1A1A,
                border_hairline: 0xFFFFFF,
                accent_primary: 0xBB86FC,
                accent_deep: 0x9D6CFF,
                accent_soft_bg: 0x2D1B4E,
                text_primary: 0xFFFFFF,
                text_secondary: 0xE0E0E0,
                text_muted: 0xB0B0B0,
                text_on_accent: 0x000000,
                text_on_status: 0x000000,
                code_bg: 0x000000,
                code_text: 0xE0D0FF,
                status_ok: 0x69F0AE,
                status_warn: 0xFFD600,
                status_crit: 0xFF5252,
                status_info: 0x82B1FF,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub bg_base: u32,
    pub bg_header: u32,
    pub bg_surface: u32,
    pub bg_card: u32,
    pub bg_elevated: u32,
    pub border_hairline: u32,
    pub accent_primary: u32,
    pub accent_deep: u32,
    pub accent_soft_bg: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_on_accent: u32,
    pub text_on_status: u32,
    pub code_bg: u32,
    pub code_text: u32,
    pub status_ok: u32,
    pub status_warn: u32,
    pub status_crit: u32,
    pub status_info: u32,
}

/// WCAG contrast ratio calculation (21:1 max, 1:1 min).
/// Returns contrast ratio between two sRGB colors (0xRRGGBB).
pub fn contrast_ratio(fg: u32, bg: u32) -> f32 {
    fn luminance(c: u32) -> f32 {
        let r = ((c >> 16) & 0xFF) as f32 / 255.0;
        let g = ((c >> 8) & 0xFF) as f32 / 255.0;
        let b = (c & 0xFF) as f32 / 255.0;
        fn chan(v: f32) -> f32 {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b)
    }
    let l1 = luminance(fg);
    let l2 = luminance(bg);
    if l1 > l2 {
        (l1 + 0.05) / (l2 + 0.05)
    } else {
        (l2 + 0.05) / (l1 + 0.05)
    }
}

/// Validates that a palette meets WCAG AA (4.5:1 normal, 3:1 large) and AAA (7:1 normal, 4.5:1 large) for key text/background pairs.
pub fn validate_palette_contrast(palette: &ThemePalette) -> Vec<(String, f32, bool, bool)> {
    let mut results = Vec::new();
    // Primary text on base background
    let ratio = contrast_ratio(palette.text_primary, palette.bg_base);
    results.push((
        "text_primary on bg_base".into(),
        ratio,
        ratio >= 4.5,
        ratio >= 7.0,
    ));
    // Secondary text on base background
    let ratio = contrast_ratio(palette.text_secondary, palette.bg_base);
    results.push((
        "text_secondary on bg_base".into(),
        ratio,
        ratio >= 4.5,
        ratio >= 7.0,
    ));
    // Muted text on base background (large text only)
    let ratio = contrast_ratio(palette.text_muted, palette.bg_base);
    results.push((
        "text_muted on bg_base (large)".into(),
        ratio,
        ratio >= 3.0,
        ratio >= 4.5,
    ));
    // Text on accent
    let ratio = contrast_ratio(palette.text_on_accent, palette.accent_primary);
    results.push(("text_on_accent".into(), ratio, ratio >= 4.5, ratio >= 7.0));
    // Text on status colors
    let ratio = contrast_ratio(palette.text_on_status, palette.status_ok);
    results.push((
        "text_on_status_ok".into(),
        ratio,
        ratio >= 4.5,
        ratio >= 7.0,
    ));
    let ratio = contrast_ratio(palette.text_on_status, palette.status_warn);
    results.push((
        "text_on_status_warn".into(),
        ratio,
        ratio >= 4.5,
        ratio >= 7.0,
    ));
    let ratio = contrast_ratio(palette.text_on_status, palette.status_crit);
    results.push((
        "text_on_status_crit".into(),
        ratio,
        ratio >= 4.5,
        ratio >= 7.0,
    ));
    // Code text on code background
    let ratio = contrast_ratio(palette.code_text, palette.code_bg);
    results.push((
        "code_text on code_bg".into(),
        ratio,
        ratio >= 4.5,
        ratio >= 7.0,
    ));
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_cycles_across_all_four_pycentric_modes() {
        let m0 = ThemeMode::Light;
        let m1 = m0.next();
        let m2 = m1.next();
        let m3 = m2.next();
        let m4 = m3.next();
        assert_eq!(m1, ThemeMode::Dark);
        assert_eq!(m2, ThemeMode::WarmPaper);
        assert_eq!(m3, ThemeMode::HighContrast);
        assert_eq!(m4, ThemeMode::Light);
    }

    #[test]
    fn palettes_use_distinct_backgrounds() {
        let light = ThemeMode::Light.palette();
        let dark = ThemeMode::Dark.palette();
        let warm = ThemeMode::WarmPaper.palette();
        let hc = ThemeMode::HighContrast.palette();
        assert_eq!(light.bg_base, 0xF8F7FC);
        assert_eq!(dark.bg_base, 0x0B0F19);
        assert_eq!(warm.bg_base, 0xFDF8F3);
        assert_eq!(hc.bg_base, 0x000000);
        assert_ne!(light.bg_base, dark.bg_base);
        assert_ne!(light.bg_base, warm.bg_base);
        assert_ne!(dark.bg_base, hc.bg_base);
    }

    #[test]
    fn all_palettes_pass_wcag_aa_for_primary_text() {
        for mode in [
            ThemeMode::Light,
            ThemeMode::Dark,
            ThemeMode::WarmPaper,
            ThemeMode::HighContrast,
        ] {
            let palette = mode.palette();
            let results = validate_palette_contrast(&palette);
            // Primary text on base must meet WCAG AA (4.5:1)
            let primary = results
                .iter()
                .find(|(name, _, _, _)| name == "text_primary on bg_base");
            assert!(primary.is_some(), "primary contrast check must exist");
            if let Some(primary) = primary {
                assert!(
                    primary.2,
                    "Theme {:?} primary text contrast {:.2}:1 fails WCAG AA",
                    mode, primary.1
                );
            }
        }
    }

    #[test]
    fn high_contrast_palette_passes_wcag_aaa_for_primary_text() {
        let palette = ThemeMode::HighContrast.palette();
        let results = validate_palette_contrast(&palette);
        let primary = results
            .iter()
            .find(|(name, _, _, _)| name == "text_primary on bg_base");
        assert!(primary.is_some(), "primary contrast check must exist");
        if let Some(primary) = primary {
            assert!(
                primary.3,
                "HighContrast primary text contrast {:.2}:1 fails WCAG AAA",
                primary.1
            );
        }
    }

    #[test]
    fn contrast_ratio_calculation_correct() {
        // Black on white = 21:1
        assert!((contrast_ratio(0x000000, 0xFFFFFF) - 21.0).abs() < 0.1);
        // White on black = 21:1
        assert!((contrast_ratio(0xFFFFFF, 0x000000) - 21.0).abs() < 0.1);
        // Same color = 1:1
        assert!((contrast_ratio(0x808080, 0x808080) - 1.0).abs() < 0.01);
    }
}
