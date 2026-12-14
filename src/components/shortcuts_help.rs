use crate::shortcuts::{SHORTCUTS_HELP, label};
use crate::widgets::click_area::click_area;
use crate::{Message, style::Theme};
use iced::{
    Alignment, Border, Element, Length, Padding,
    widget::{column, container, row, text},
};

pub fn c_shortcuts_help<'a>(theme: &'a Theme) -> Element<'a, Message> {
    let mut sections = row![].spacing(32);

    for (title, shortcuts) in SHORTCUTS_HELP {
        let mut section = column![text(*title).size(16)].spacing(8);

        for (keys, description) in *shortcuts {
            section = section.push(
                row![
                    // Ctrl+Alt+Shift+C needs more room than ⌘⌥⇧C
                    container(text(label(keys)).color(theme.colors.demo_text))
                        .width(if cfg!(target_os = "macos") { 90 } else { 170 }),
                    text(label(description)),
                ]
                .align_y(Alignment::Center),
            );
        }

        sections = sections.push(section.width(Length::Fill));
    }

    click_area(
        container(column![text("Keyboard shortcuts").size(20), sections].spacing(18))
            .width(680)
            .padding(Padding::new(24.0))
            .style(|_| container::Style {
                background: Some(theme.colors.foreground.into()),
                border: Border {
                    color: theme.colors.line,
                    width: 1.0,
                    radius: 4.into(),
                },
                ..Default::default()
            }),
    )
    .on_enter(Message::EnterCenteredOverlay)
    .on_exit(Message::ExitCenteredOverlay)
    .into()
}
