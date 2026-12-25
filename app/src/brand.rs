use rookery::tokens::{Accent, Brand, Chrome, Color, neutral};
use rookery::ui::Glyph;

const BLUE: Color = Color::hex(0x005DFF);
const DARK_BLUE: Color = Color::hex(0x004AD1);
const LIGHT_BLUE: Color = Color::hex(0x7DA9FF);
const SOFT_BLUE_ON_LIGHT: Color = Color::hex(0xEBF1FF);
const SOFT_BLUE_ON_DARK: Color = Color::hex(0x0B2354);
const BLUE_GRAY: [Color; 3] = [
    Color::hex(0x252A33),
    Color::hex(0x2F343E),
    Color::hex(0x393F48),
];

const ACCENT: Accent = Accent {
    background: BLUE,
    hover: DARK_BLUE,
    on_accent: neutral::N0,
};

pub const MAGPIE: Brand = Brand {
    accent_light: ACCENT,
    accent_dark: ACCENT,
    text_light: BLUE,
    text_dark: LIGHT_BLUE,
    soft_light: SOFT_BLUE_ON_LIGHT,
    soft_dark: SOFT_BLUE_ON_DARK,
    chrome_light: Chrome {
        background: BLUE,
        text: neutral::N0,
        text_medium: neutral::N0.with_opacity(90),
        hover: neutral::N0.with_opacity(14),
        outline: BLUE,
        active: neutral::N0,
        active_count: neutral::N500,
    },
    chrome_dark: Chrome {
        background: BLUE_GRAY[0],
        text: neutral::N0,
        text_medium: neutral::N300,
        hover: BLUE_GRAY[1],
        outline: BLUE_GRAY[0],
        active: BLUE_GRAY[2],
        active_count: neutral::N300,
    },
};

pub const GLYPH_SIDE: u8 = 5;
pub const FRAME_PATTERN: [u8; GLYPH_SIDE as usize] = [0b11111, 0b10001, 0b10101, 0b10001, 0b11111];
pub const FRAME_GLYPH: Glyph = Glyph::new(FRAME_PATTERN);

#[cfg(test)]
mod tests {
    use rookery::tokens::{ColorMode, Theme};

    use super::MAGPIE;

    const MIN_TEXT_CONTRAST: f64 = 4.5;

    #[test]
    fn text_is_readable_in_light_and_dark() {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            let theme = Theme::new(&MAGPIE, mode);
            let pairs = [
                (theme.on_accent, theme.accent),
                (theme.accent_text, theme.background.panel),
                (theme.accent_text, theme.soft),
                (theme.chrome.text, theme.chrome.background),
                (theme.chrome.active_count, theme.chrome.active),
            ];
            for (text, background) in pairs {
                assert!(text.contrast(background) >= MIN_TEXT_CONTRAST, "{mode:?}");
            }
        }
    }
}
