use crate::Message;
use crate::widgets::click_area::click_area;
use iced::widget::{column, container, text};
use iced::{Alignment, Border, Color, Element, Length, padding};

pub fn login<'a>(
    theme: &'a crate::style::Theme,
    session_expired: bool,
    signing_in: bool,
    sign_in_error: &'a Option<String>,
) -> Element<'a, Message> {
    let mut content = column![].spacing(20).align_x(Alignment::Center);

    if session_expired {
        content = content.push(
            text("Your session has expired. Please sign in again.")
                .color(Color::from_rgb(1.0, 0.6, 0.2)),
        );
    }

    content = content.push(
        text("Sign in with your work account. Microsoft's sign-in page opens in a separate window.")
            .color(theme.colors.demo_text),
    );

    let label = if signing_in {
        "Signing in…"
    } else {
        "Sign in with Microsoft"
    };
    let mut button = click_area(
        container(text(label))
            .padding(padding::vertical(10).horizontal(20))
            .style(move |_| container::Style {
                background: Some(theme.colors.background_button.into()),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
    );
    // While the sign-in window is open, a second click would only open another one
    if !signing_in {
        button = button
            .on_press(Message::SignIn)
            .interaction(iced::mouse::Interaction::Pointer);
    }
    content = content.push(button);

    if signing_in {
        content = content.push(
            text("Finish signing in in the window that opened.").color(theme.colors.demo_text),
        );
    }

    if let Some(error) = sign_in_error {
        content = content.push(text(error.as_str()).color(Color::from_rgb(1.0, 0.4, 0.4)));
    }

    container(content)
        .center(Length::Fill)
        .padding(40)
        .into()
}
