use iced::widget::{container, row, text};
use iced::{Alignment, Element, Length, padding};

use crate::components::horizontal_line::c_horizontal_line;
use crate::{Message, style::Theme};

// A line across the conversation with the day in the middle, shown before the first message
// of each day
pub fn c_day_divider(theme: &Theme, label: String) -> Element<'_, Message> {
    container(
        row![
            c_horizontal_line(theme, Length::Fill),
            text(label).size(12).color(theme.colors.demo_text),
            c_horizontal_line(theme, Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding(padding::vertical(12))
    .into()
}
