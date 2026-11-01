use crate::Message;
use crate::components::cached_image::cached_image_path;
use crate::utils::project_dirs;
use crate::widgets::gif::Gif;
use iced::Element;
use crate::widgets::click_area::click_area;
use iced::widget::{container, image};

pub fn c_expanded_image<'a>(identifier: &String, image_type: &String) -> Element<'a, Message> {
    click_area(if image_type == "gif" {
        let project_dirs = project_dirs();
        let mut image_path = project_dirs.unwrap().cache_dir().to_path_buf();
        image_path.push("image-cache");
        image_path.push(format!("{}.{}", identifier, image_type));
        container(Gif::new(image_path))
    } else {
        container(image(cached_image_path(identifier)))
    })
    .on_enter(Message::EnterCenteredOverlay)
    .on_exit(Message::ExitCenteredOverlay)
    .into()
}
