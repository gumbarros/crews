pub mod page_activity;
pub mod page_chat;
pub mod page_login;
pub mod page_team;
use crate::Message;
use iced::Element;
use iced::widget::{column, row, stack};

pub fn app<'a>(
    top_bar: Element<'a, Message>,
    banner: Option<Element<'a, Message>>,
    sidebar: Element<'a, Message>,
    content: Element<'a, Message>,
    overlay: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let layout = column![top_bar].push(banner).push(row![sidebar, content]);

    if let Some(overlay) = overlay {
        stack![layout, overlay].into()
    } else {
        stack![layout].into()
    }
}
