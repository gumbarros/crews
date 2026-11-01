// How Adaptive Card semantics (sizes, colors, spacing, container styles) look in this app: the
// single place to tweak the card look, like the hostConfig of the official renderers.

use super::adaptive::{ContainerStyle, FontSize, ImageSize, Spacing, TextColor};
use crate::style;
use iced::Color;

pub struct HostStyle {
    pub text: Color,
    pub link: Color,
    pub selection: Color,
    pub line: Color,
    pub good: Color,
    pub warning: Color,
    pub attention: Color,
    pub accent: Color,
    pub card_background: Color,
    pub button_border: Color,
    pub disabled_text: Color,
    pub initials_background: Color,
    pub card_padding: f32,
    pub card_radius: f32,
    pub card_max_width: f32,
}

impl HostStyle {
    pub fn new(theme: &style::Theme) -> HostStyle {
        let colors = &theme.colors;
        HostStyle {
            text: colors.text,
            link: colors.text_link,
            selection: colors.text_selection,
            line: colors.line,
            good: colors.status_available,
            warning: colors.status_away,
            attention: Color::from_rgb8(0xf1, 0x70, 0x7b),
            accent: colors.text_link,
            card_background: colors.foreground_surface,
            button_border: colors.line,
            disabled_text: colors.demo_text,
            initials_background: colors.emotion_selected_line,
            card_padding: 12.0,
            card_radius: 8.0,
            card_max_width: 560.0,
        }
    }

    pub fn font_size(&self, size: FontSize) -> f32 {
        match size {
            FontSize::Small => 13.0,
            FontSize::Default => 15.0,
            FontSize::Medium => 17.0,
            FontSize::Large => 21.0,
            FontSize::ExtraLarge => 26.0,
        }
    }

    pub fn text_color(&self, color: TextColor, is_subtle: bool) -> Color {
        let color = match color {
            TextColor::Default | TextColor::Light => self.text,
            // "Dark" is meant for light hosts; on this dark theme it reads as a softer white
            TextColor::Dark => self.disabled_text,
            TextColor::Accent => self.accent,
            TextColor::Good => self.good,
            TextColor::Warning => self.warning,
            TextColor::Attention => self.attention,
        };
        if is_subtle { Color { a: color.a * 0.7, ..color } } else { color }
    }

    pub fn spacing(&self, spacing: Spacing) -> f32 {
        match spacing {
            Spacing::None => 0.0,
            Spacing::Small => 4.0,
            Spacing::Default => 8.0,
            Spacing::Medium => 12.0,
            Spacing::Large => 16.0,
            Spacing::ExtraLarge => 24.0,
            Spacing::Padding => self.card_padding,
        }
    }

    // A tinted surface on top of the card; None keeps the card's own background
    pub fn container_background(&self, style: ContainerStyle) -> Option<Color> {
        let tint = |color: Color, amount: f32| mix(self.card_background, color, amount);
        match style {
            ContainerStyle::Default => None,
            ContainerStyle::Emphasis => Some(tint(self.text, 0.05)),
            ContainerStyle::Good => Some(tint(self.good, 0.15)),
            ContainerStyle::Warning => Some(tint(self.warning, 0.15)),
            ContainerStyle::Attention => Some(tint(self.attention, 0.15)),
            ContainerStyle::Accent => Some(tint(self.accent, 0.15)),
        }
    }

    // Width of an image that has no pixel size
    pub fn image_size(&self, size: ImageSize) -> Option<f32> {
        match size {
            ImageSize::Small => Some(32.0),
            ImageSize::Medium => Some(52.0),
            ImageSize::Large => Some(100.0),
            ImageSize::Auto | ImageSize::Stretch => None,
        }
    }

    // Images that size themselves stay at most this big, so a bot can't fill the chat
    pub fn auto_image_max(&self) -> f32 {
        64.0
    }

    pub fn stretch_image_max(&self) -> f32 {
        self.card_max_width - 2.0 * self.card_padding
    }
}

fn mix(base: Color, over: Color, amount: f32) -> Color {
    Color {
        r: base.r + (over.r - base.r) * amount,
        g: base.g + (over.g - base.g) * amount,
        b: base.b + (over.b - base.b) * amount,
        a: base.a,
    }
}
