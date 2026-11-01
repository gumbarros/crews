use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, renderer, widget};
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size};

use crate::Theme;

// A vertical strip that resizes the panel to its left by dragging. It only publishes while a
// drag is in progress, and only when the width changes by a whole pixel, so plain mouse moves
// over the window don't rebuild the UI.
pub fn resize_handle<'a, Message: 'a>(
    width: f32,
    min: f32,
    max: f32,
    on_resize: impl Fn(f32) -> Message + 'a,
) -> ResizeHandle<'a, Message> {
    ResizeHandle {
        width,
        min,
        max,
        on_resize: Box::new(on_resize),
        on_release: None,
        on_double_click: None,
        thickness: 5.0,
        color: Color::TRANSPARENT,
    }
}

pub struct ResizeHandle<'a, Message> {
    width: f32,
    min: f32,
    max: f32,
    on_resize: Box<dyn Fn(f32) -> Message + 'a>,
    on_release: Option<Message>,
    on_double_click: Option<Message>,
    thickness: f32,
    color: Color,
}

#[derive(Default)]
struct State {
    // Cursor x and panel width when the drag started
    drag: Option<(f32, f32)>,
    is_hovered: bool,
    last_click: Option<mouse::Click>,
}

impl<Message> ResizeHandle<'_, Message> {
    pub fn on_release(mut self, message: Message) -> Self {
        self.on_release = Some(message);
        self
    }

    pub fn on_double_click(mut self, message: Message) -> Self {
        self.on_double_click = Some(message);
        self
    }

    // The line drawn while hovering or dragging
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

impl<Message> Widget<Message, Theme, Renderer> for ResizeHandle<'_, Message>
where
    Message: Clone,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<State>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.thickness), Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut widget::Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(self.thickness, Length::Fill, Size::ZERO))
    }

    fn update(
        &mut self,
        tree: &mut widget::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(position) = cursor.position_over(bounds) {
                    let click = mouse::Click::new(position, mouse::Button::Left, state.last_click);
                    state.last_click = Some(click);

                    if click.kind() == mouse::click::Kind::Double
                        && let Some(on_double_click) = &self.on_double_click
                    {
                        state.drag = None;
                        shell.publish(on_double_click.clone());
                    } else {
                        state.drag = Some((position.x, self.width));
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some((start_x, start_width)) = state.drag {
                    let width = (start_width + position.x - start_x)
                        .round()
                        .clamp(self.min, self.max);
                    if width != self.width {
                        shell.publish((self.on_resize)(width));
                    }
                    shell.capture_event();
                } else {
                    let is_hovered = cursor.is_over(bounds);
                    if is_hovered != state.is_hovered {
                        state.is_hovered = is_hovered;
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.drag.take().is_some() {
                    state.is_hovered = cursor.is_over(bounds);
                    if let Some(on_release) = &self.on_release {
                        shell.publish(on_release.clone());
                    }
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if state.drag.is_some() || cursor.is_over(layout.bounds()) {
            mouse::Interaction::ResizingHorizontally
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let state = tree.state.downcast_ref::<State>();
        if state.drag.is_none() && !state.is_hovered {
            return;
        }

        let bounds = layout.bounds();
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: bounds.x + bounds.width - 2.0,
                    width: 2.0,
                    ..bounds
                },
                ..renderer::Quad::default()
            },
            self.color,
        );
    }
}

impl<'a, Message> From<ResizeHandle<'a, Message>> for Element<'a, Message>
where
    Message: Clone + 'a,
{
    fn from(handle: ResizeHandle<'a, Message>) -> Self {
        Element::new(handle)
    }
}
