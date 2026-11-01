use crate::api::Profile;
use crate::components::horizontal_line::c_horizontal_line;
use crate::parsing::message_plain_text;
use crate::{Message, style};
use iced::alignment::Vertical;
use crate::widgets::click_area::click_area;
use iced::widget::{column, container, row, space, text};
use iced::{Border, Element};

pub fn c_more_options<'a>(
    theme: &'a style::Theme,
    message: crate::api::Message,
    // The chat or channel the message lives in
    thread_id: &str,
    can_reply: bool,
    me: &Profile,
) -> Element<'a, Message> {
    let mut actions_column = column![
        click_area(
            row![
                style::icon(theme, "smile.svg")
                    .width(19)
                    .height(19),
                text("Add reaction")
            ]
            .align_y(Vertical::Center)
            .spacing(8)
        )
        .interaction(iced::mouse::Interaction::Pointer)
        .on_press(Message::ToggleMessageEmojiPicker(
            message.id.clone().unwrap()
        )),
        c_horizontal_line(theme, 200.into()),
    ]
    .spacing(12);

    if can_reply {
        actions_column = actions_column.push(
            click_area(
                row![
                    style::icon(theme, "reply.svg")
                        .width(19)
                        .height(19),
                    text("Reply")
                ]
                .align_y(Vertical::Center)
                .spacing(8),
            )
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press(Message::Reply(crate::draft::DraftReply::of(&message))),
        );
    }

    actions_column = actions_column.push(
        click_area(
            row![
                style::icon(theme, "copy.svg")
                    .width(19)
                    .height(19),
                text("Copy Text")
            ]
            .align_y(Vertical::Center)
            .spacing(8),
        )
        .interaction(iced::mouse::Interaction::Pointer)
        .on_press(Message::CopyText(message_plain_text(&message))),
    );

    click_area(
        container(column![
            actions_column,
            if message.from.clone().unwrap_or("none".to_string()) == format!("8:orgid:{}", me.id) {
                column![
                    space(),
                    c_horizontal_line(theme, 200.into()),
                    click_area(
                        row![
                            style::icon(theme, "pencil.svg")
                                .width(19)
                                .height(19),
                            text("Edit message")
                        ]
                        .align_y(Vertical::Center)
                        .spacing(8),
                    )
                    .interaction(iced::mouse::Interaction::Pointer)
                    .on_press(Message::EditMessage(message.id.clone().unwrap_or_default())),
                    if let Some(properties) = message.properties
                        && properties.deletetime > 0
                    {
                        click_area(
                            row![
                                style::icon(theme, "rotate-ccw.svg")
                                    .width(19)
                                    .height(19),
                                text("Restore Message")
                            ]
                            .align_y(Vertical::Center)
                            .spacing(8),
                        )
                        .interaction(iced::mouse::Interaction::Pointer)
                        .on_press(Message::Restore(thread_id.to_string(), message.id.clone()))
                    } else {
                        click_area(
                            row![
                                style::icon(theme, "trash.svg")
                                    .width(19)
                                    .height(19),
                                text("Delete Message")
                            ]
                            .align_y(Vertical::Center)
                            .spacing(8),
                        )
                        .interaction(iced::mouse::Interaction::Pointer)
                        .on_press(Message::Delete(thread_id.to_string(), message.id.clone()))
                    }
                ]
                .spacing(12)
            } else {
                column![]
            }
        ])
        .padding(15)
        .style(|_| container::Style {
            background: Some(theme.colors.tooltip.into()),
            border: Border {
                color: theme.colors.line,
                width: 1.0,
                radius: 4.into(),
            },
            ..Default::default()
        }),
    )
    .on_enter(Message::EnterMoreOptions)
    .on_exit(Message::ExitMoreOptions)
    .into()
}
