use iced::alignment::Vertical;
use iced::widget::{Column, column, container, row, space, text, text_input};
use iced::{Border, Color, Element, Length, Padding, border, mouse};

use crate::notifications::Permission;
use crate::settings::{Appearance, Settings};
use crate::shortcuts::Shortcut;
use crate::style::{Accent, Theme, ThemeName};
use crate::widgets::circle::circle;
use crate::widgets::click_area::click_area;
use crate::Message;

const CARD_WIDTH: f32 = 92.0;

pub fn c_settings<'a>(
    theme: &'a Theme,
    settings: &'a Settings,
    group_input: &str,
    group_status: Option<&str>,
    permission: Permission,
    zoom: f32,
) -> Element<'a, Message> {
    let appearance = row(
        [(Appearance::Dark, "Dark"), (Appearance::Light, "Light"), (Appearance::System, if cfg!(target_os = "macos") { "Match macOS" } else { "Match system" })].map(
            |(appearance, label)| {
                button(theme, text(label), settings.appearance == appearance, Message::SetAppearance(appearance))
            },
        ),
    )
    .spacing(6);

    let cards = |light: bool, selected: ThemeName| {
        row(ThemeName::ALL
            .into_iter()
            .filter(|name| name.is_light() == light)
            .map(|name| theme_card(theme, name, name == selected)))
        .spacing(8)
    };

    let accent_name = settings.accent.map_or("Theme default", Accent::label);
    let mut accents = row![swatch(
        theme,
        theme.name.colors().text_link,
        settings.accent.is_none(),
        Message::SetAccent(None)
    )]
    .spacing(6)
    .align_y(Vertical::Center);
    for accent in Accent::ALL {
        accents = accents.push(swatch(
            theme,
            accent.color(theme.name.is_light()),
            settings.accent == Some(accent),
            Message::SetAccent(Some(accent)),
        ));
    }
    accents = accents.push(space().width(6)).push(text(accent_name).size(13).color(theme.colors.demo_text));

    let zoom = row![
        button(theme, text("−"), false, Message::Shortcut(Shortcut::ZoomOut)),
        container(text(format!("{}%", (zoom * 100.0).round()))).width(52).center_x(52),
        button(theme, text("+"), false, Message::Shortcut(Shortcut::ZoomIn)),
        space().width(10),
        text(crate::shortcuts::label("⌘- / ⌘+")).size(13).color(theme.colors.demo_text),
    ]
    .align_y(Vertical::Center);

    let on = settings.notifications;
    let previews = settings.notification_previews;
    let status = match permission {
        Permission::Unbundled if cfg!(target_os = "macos") => {
            text("Only the installed Crews.app can show notifications.").into()
        }
        // Notifications are only posted on macOS so far (notifications.rs)
        Permission::Unbundled => text("Notifications aren't available on Linux and Windows yet.").into(),
        Permission::Denied if on => click_area(
            text("macOS blocks them. Allow Crews in System Settings › Notifications.").color(theme.colors.text_link),
        )
        .on_press(Message::OpenNotificationSettings)
        .interaction(mouse::Interaction::Pointer)
        .into(),
        _ => Element::from(text("For chats, and for @mentions in channels. Muted ones stay quiet.")),
    };
    let notifications = column![
        row![
            button(theme, text("On"), on, Message::SetNotifications(true)),
            button(theme, text("Off"), !on, Message::SetNotifications(false)),
            space().width(18),
            button(theme, text("Show the message"), previews, Message::SetNotificationPreviews(true)),
            button(theme, text("Only who sent it"), !previews, Message::SetNotificationPreviews(false)),
        ]
        .spacing(6)
        .align_y(Vertical::Center),
        container(status).style(|_| container::Style {
            text_color: Some(theme.colors.demo_text),
            ..Default::default()
        }),
    ]
    .spacing(8);

    let mut domains = row![].spacing(6).align_y(Vertical::Center);
    for group in &settings.group {
        domains = domains.push(button(
            theme,
            row![text(group.domain.as_str()), text("×").color(theme.colors.demo_text)].spacing(6),
            false,
            Message::RemoveGroupDomain(group.domain.clone()),
        ));
    }
    let group_note = group_status.unwrap_or(
        "Your own organization always counts. Add the domains of others whose people are colleagues too, like the rest of a corporate group: their chats, teams and guests show instead of being left out.",
    );
    let organization = column![
        row![
            container(
                text_input("Add a domain, like fabrikam.com", group_input)
                    .on_input(Message::GroupDomainInput)
                    .on_submit(Message::AddGroupDomain)
                    .padding(Padding::from([4, 8]))
                    .style(|_, _| theme.stylesheet.input)
            )
            .width(240),
            domains,
        ]
        .spacing(10)
        .align_y(Vertical::Center),
        text(group_note.to_string()).color(theme.colors.demo_text),
    ]
    .spacing(8);

    let content = column![
        row![
            text("Settings").size(20),
            space().width(Length::Fill),
            text("esc to close").size(13).color(theme.colors.demo_text)
        ]
        .align_y(Vertical::Center),
        section(theme, "Appearance", appearance),
        section(theme, "Dark theme", cards(false, settings.dark_theme)),
        section(theme, "Light theme", cards(true, settings.light_theme)),
        section(theme, "Accent", accents),
        section(theme, "Zoom", zoom),
        section(theme, "Notifications", notifications),
        section(theme, "Organization", organization),
        text("Saved on this computer, and picked up by your other open Crews windows.")
            .size(12)
            .color(theme.colors.demo_text),
    ]
    .spacing(18);

    click_area(
        container(content)
            .width(640)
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

fn section<'a>(theme: &Theme, title: &'a str, content: impl Into<Element<'a, Message>>) -> Column<'a, Message> {
    column![text(title).size(13).color(theme.colors.demo_text), content.into()].spacing(8)
}

fn button<'a>(
    theme: &Theme,
    label: impl Into<Element<'a, Message>>,
    selected: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let colors = theme.colors;
    click_area(
        container(label)
            .padding(Padding::from([4, 12]))
            .style(move |_| container::Style {
                background: Some(
                    if selected { colors.foreground_button_nobg_selected } else { colors.background_button }.into(),
                ),
                border: Border {
                    color: if selected { colors.text_link } else { colors.line },
                    width: 1.0,
                    radius: 6.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(on_press)
    .interaction(mouse::Interaction::Pointer)
    .into()
}

// A small picture of the theme: its sidebar, and lines of text, a link and code on its background
fn theme_card<'a>(theme: &Theme, name: ThemeName, selected: bool) -> Element<'a, Message> {
    let preview = name.colors();
    let bar = |color: Color, width: f32| {
        container(space().width(width).height(4)).style(move |_| container::Style {
            background: Some(color.into()),
            border: border::rounded(2),
            ..Default::default()
        })
    };
    let picture = container(
        row![
            container(space().width(12).height(Length::Fill)).style(move |_| container::Style {
                background: Some(preview.foreground.into()),
                ..Default::default()
            }),
            column![
                bar(preview.text, 46.0),
                bar(preview.demo_text, 34.0),
                bar(preview.text_link, 40.0),
                bar(preview.text_code, 26.0),
            ]
            .spacing(4)
            .padding(Padding::new(7.0)),
        ]
        .height(52),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(preview.background.into()),
        border: border::rounded(4),
        ..Default::default()
    });

    let colors = theme.colors;
    click_area(
        container(column![picture, text(name.label()).size(12)].spacing(6))
            .width(CARD_WIDTH)
            .padding(Padding::new(4.0))
            .style(move |_| container::Style {
                border: Border {
                    color: if selected { colors.text_link } else { Color::TRANSPARENT },
                    width: 2.0,
                    radius: 6.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Message::PickTheme(name))
    .interaction(mouse::Interaction::Pointer)
    .into()
}

fn swatch<'a>(theme: &Theme, color: Color, selected: bool, on_press: Message) -> Element<'a, Message> {
    let ring = theme.colors.text;
    click_area(container(circle(9.0, color)).padding(Padding::new(2.0)).style(move |_| container::Style {
        border: Border {
            color: if selected { ring } else { Color::TRANSPARENT },
            width: 2.0,
            radius: 13.into(),
        },
        ..Default::default()
    }))
    .on_press(on_press)
    .interaction(mouse::Interaction::Pointer)
    .into()
}

