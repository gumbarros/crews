// Typed Adaptive Card model, parsed leniently so cards from any schema version render what we
// understand. Elements are parsed one at a time: an unknown or malformed element becomes
// `Unknown` (honouring its `fallback`) and never breaks its siblings. Enum-like properties are
// case-insensitive, as the spec says, and fall back to their default on values we don't know.

use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub body: Vec<Node>,
    pub actions: Vec<Action>,
    pub fallback_text: Option<String>,
    // msteams.width = "full" lifts the card's max width
    pub full_width: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub common: Common,
    pub element: Element,
}

// Properties every element has
#[derive(Debug, Clone, PartialEq)]
pub struct Common {
    pub id: Option<String>,
    pub is_visible: bool,
    pub spacing: Spacing,
    pub separator: bool,
    pub target_width: Option<TargetWidth>,
    pub horizontal_alignment: HorizontalAlignment,
}

impl Default for Common {
    fn default() -> Self {
        Common {
            id: None,
            is_visible: true,
            spacing: Spacing::Default,
            separator: false,
            target_width: None,
            horizontal_alignment: HorizontalAlignment::Left,
        }
    }
}

impl Common {
    // Whether the element shows at the card's current width
    pub fn shows_at(&self, width: WidthClass) -> bool {
        self.is_visible && self.target_width.is_none_or(|target| target.matches(width))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    TextBlock(TextBlock),
    RichTextBlock(Vec<TextRun>),
    Image(Image),
    ImageSet { images: Vec<Image>, image_size: ImageSize },
    Container(Container),
    ColumnSet(ColumnSet),
    FactSet(Vec<Fact>),
    ActionSet(Vec<Action>),
    Table(Table),
    // An element we can't draw: its fallback, if it named one, shows instead
    Unknown { type_name: String, fallback: Option<Box<Node>> },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextStyle {
    pub size: FontSize,
    pub weight: FontWeight,
    pub color: TextColor,
    pub is_subtle: bool,
    pub font_type: FontType,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextBlock {
    pub text: String,
    pub style: TextStyle,
    pub max_lines: Option<u32>,
    pub wrap: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub style: TextStyle,
    pub italic: bool,
    pub strikethrough: bool,
    pub underline: bool,
    pub select_action: Option<Action>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Image {
    pub url: String,
    pub alt_text: Option<String>,
    pub size: ImageSize,
    pub style: ImageStyle,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub select_action: Option<Box<Action>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Container {
    pub items: Vec<Node>,
    pub style: Option<ContainerStyle>,
    pub vertical_alignment: VerticalAlignment,
    pub select_action: Option<Box<Action>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColumnSet {
    pub columns: Vec<Column>,
    pub style: Option<ContainerStyle>,
    pub select_action: Option<Box<Action>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub common: Common,
    pub width: ColumnWidth,
    pub container: Container,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub title: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    pub columns: Vec<ColumnWidth>,
    pub rows: Vec<TableRow>,
    pub first_row_as_header: bool,
    pub show_grid_lines: bool,
    pub grid_style: Option<ContainerStyle>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableRow {
    pub style: Option<ContainerStyle>,
    pub cells: Vec<Container>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    OpenUrl { title: String, url: String },
    // Submit and Execute need a bot invoke round-trip; kept so they can be wired up later
    Submit { title: String },
    Execute { title: String },
    ShowCard { title: String, card: Box<Card> },
    ToggleVisibility { title: String, target_elements: Vec<String> },
    Unknown { type_name: String },
}

impl Action {
    pub fn url(&self) -> Option<&str> {
        match self {
            Action::OpenUrl { url, .. } => Some(url),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColumnWidth {
    Auto,
    Stretch,
    Px(f32),
    Weight(f32),
}

impl Default for ColumnWidth {
    fn default() -> Self {
        ColumnWidth::Stretch
    }
}

// The host's width buckets that `targetWidth` refers to
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WidthClass {
    VeryNarrow,
    Narrow,
    Standard,
    Wide,
}

impl WidthClass {
    pub fn from_width(width: f32) -> WidthClass {
        match width {
            w if w <= 216.0 => WidthClass::VeryNarrow,
            w if w <= 413.0 => WidthClass::Narrow,
            w if w <= 640.0 => WidthClass::Standard,
            _ => WidthClass::Wide,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TargetWidth {
    Exactly(WidthClass),
    AtLeast(WidthClass),
    AtMost(WidthClass),
}

impl TargetWidth {
    fn parse(value: &str) -> Option<TargetWidth> {
        let value = value.trim().to_lowercase();
        let (kind, class) = value.split_once(':').unwrap_or(("", value.as_str()));
        let class = WidthClass::from_lowercase(class.trim())?;
        match kind.trim() {
            "" => Some(TargetWidth::Exactly(class)),
            "atleast" => Some(TargetWidth::AtLeast(class)),
            "atmost" => Some(TargetWidth::AtMost(class)),
            _ => None,
        }
    }

    pub fn matches(&self, width: WidthClass) -> bool {
        match *self {
            TargetWidth::Exactly(class) => width == class,
            TargetWidth::AtLeast(class) => width >= class,
            TargetWidth::AtMost(class) => width <= class,
        }
    }
}

// Enum-like properties: matched case-insensitively, unknown values fall back to the default
pub trait FromLowercase: Sized {
    fn from_lowercase(value: &str) -> Option<Self>;
}

macro_rules! lowercase_enum {
    ($name:ident { $($variant:ident = $text:literal),+ $(,)? } default $default:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($variant),+ }

        impl Default for $name {
            fn default() -> Self { $name::$default }
        }

        impl FromLowercase for $name {
            fn from_lowercase(value: &str) -> Option<Self> {
                match value {
                    $($text => Some($name::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

lowercase_enum!(Spacing { None = "none", Small = "small", Default = "default", Medium = "medium", Large = "large", ExtraLarge = "extralarge", Padding = "padding" } default Default);
lowercase_enum!(FontSize { Small = "small", Default = "default", Medium = "medium", Large = "large", ExtraLarge = "extralarge" } default Default);
lowercase_enum!(FontWeight { Lighter = "lighter", Default = "default", Bolder = "bolder" } default Default);
lowercase_enum!(FontType { Default = "default", Monospace = "monospace" } default Default);
lowercase_enum!(TextColor { Default = "default", Dark = "dark", Light = "light", Accent = "accent", Good = "good", Warning = "warning", Attention = "attention" } default Default);
lowercase_enum!(HorizontalAlignment { Left = "left", Center = "center", Right = "right" } default Left);
lowercase_enum!(VerticalAlignment { Top = "top", Center = "center", Bottom = "bottom" } default Top);
lowercase_enum!(ContainerStyle { Default = "default", Emphasis = "emphasis", Good = "good", Attention = "attention", Warning = "warning", Accent = "accent" } default Default);
lowercase_enum!(ImageSize { Auto = "auto", Stretch = "stretch", Small = "small", Medium = "medium", Large = "large" } default Auto);
lowercase_enum!(ImageStyle { Default = "default", Person = "person", RoundedCorners = "roundedcorners" } default Default);

impl FromLowercase for WidthClass {
    fn from_lowercase(value: &str) -> Option<Self> {
        match value {
            "verynarrow" => Some(WidthClass::VeryNarrow),
            "narrow" => Some(WidthClass::Narrow),
            "standard" => Some(WidthClass::Standard),
            "wide" => Some(WidthClass::Wide),
            _ => None,
        }
    }
}

fn parse_optional_enum<T: FromLowercase>(value: Option<&Value>) -> Option<T> {
    value
        .and_then(Value::as_str)
        .and_then(|value| T::from_lowercase(&value.trim().to_lowercase()))
}

pub fn parse_enum<T: FromLowercase + Default>(value: Option<&Value>) -> T {
    parse_optional_enum(value).unwrap_or_default()
}

fn string(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn boolean(value: &Value, key: &str, default: bool) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn array<'v>(value: &'v Value, key: &str) -> &'v [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

// "16px" or 16 → 16.0; "auto", "stretch" and anything unusable → None
pub fn parse_pixels(value: Option<&Value>) -> Option<f32> {
    let pixels = match value? {
        Value::Number(number) => number.as_f64()? as f32,
        Value::String(text) => text.trim().to_lowercase().strip_suffix("px")?.trim().parse().ok()?,
        _ => return None,
    };
    (pixels.is_finite() && pixels > 0.0).then_some(pixels)
}

pub fn parse_column_width(value: Option<&Value>) -> ColumnWidth {
    let weight = |weight: f64| {
        (weight.is_finite() && weight > 0.0).then_some(ColumnWidth::Weight(weight as f32))
    };
    match value {
        Some(Value::Number(number)) => number.as_f64().and_then(weight),
        Some(Value::String(text)) => match text.trim().to_lowercase().as_str() {
            "auto" => Some(ColumnWidth::Auto),
            "stretch" => Some(ColumnWidth::Stretch),
            text if text.ends_with("px") => parse_pixels(value).map(ColumnWidth::Px),
            text => text.parse().ok().and_then(weight),
        },
        _ => None,
    }
    .unwrap_or_default()
}

fn parse_common(value: &Value) -> Common {
    Common {
        id: string(value, "id"),
        is_visible: boolean(value, "isVisible", true),
        spacing: parse_enum(value.get("spacing")),
        separator: boolean(value, "separator", false),
        target_width: value.get("targetWidth").and_then(Value::as_str).and_then(TargetWidth::parse),
        horizontal_alignment: parse_enum(value.get("horizontalAlignment")),
    }
}

fn parse_text_style(value: &Value) -> TextStyle {
    TextStyle {
        size: parse_enum(value.get("size")),
        weight: parse_enum(value.get("weight")),
        color: parse_enum(value.get("color")),
        is_subtle: boolean(value, "isSubtle", false),
        font_type: parse_enum(value.get("fontType")),
    }
}

pub fn parse_card(value: &Value) -> Card {
    let msteams = value.get("msteams").or_else(|| value.get("msTeams"));
    Card {
        body: parse_nodes(array(value, "body")),
        actions: parse_actions(array(value, "actions")),
        fallback_text: string(value, "fallbackText").filter(|text| !text.trim().is_empty()),
        full_width: msteams
            .and_then(|msteams| msteams.get("width"))
            .and_then(Value::as_str)
            .is_some_and(|width| width.eq_ignore_ascii_case("full")),
    }
}

pub fn parse_nodes(values: &[Value]) -> Vec<Node> {
    values.iter().filter_map(parse_node).collect()
}

// None when the element asks to be dropped
pub fn parse_node(value: &Value) -> Option<Node> {
    let type_name = value.get("type")?.as_str().unwrap_or_default().to_string();
    let common = parse_common(value);

    let element = match type_name.as_str() {
        "TextBlock" => parse_text_block(value),
        "RichTextBlock" => parse_rich_text_block(value),
        "Image" => parse_image(value).map(Element::Image),
        "ImageSet" => Some(Element::ImageSet {
            images: array(value, "images").iter().filter_map(parse_image).collect(),
            image_size: parse_enum(value.get("imageSize")),
        }),
        "Container" => Some(Element::Container(parse_container(value, "items"))),
        "ColumnSet" => Some(Element::ColumnSet(ColumnSet {
            columns: array(value, "columns").iter().map(parse_column).collect(),
            style: parse_optional_enum(value.get("style")),
            select_action: parse_select_action(value),
        })),
        "FactSet" => Some(Element::FactSet(
            array(value, "facts")
                .iter()
                .map(|fact| Fact {
                    title: string(fact, "title").unwrap_or_default(),
                    value: string(fact, "value").unwrap_or_default(),
                })
                .collect(),
        )),
        "ActionSet" => Some(Element::ActionSet(parse_actions(array(value, "actions")))),
        "Table" => Some(Element::Table(parse_table(value))),
        _ => None,
    };

    let element = match element {
        Some(element) => element,
        None => {
            let fallback = match value.get("fallback") {
                Some(Value::String(text)) if text.eq_ignore_ascii_case("drop") => return None,
                Some(fallback @ Value::Object(_)) => parse_node(fallback).map(Box::new),
                _ => None,
            };
            Element::Unknown { type_name, fallback }
        }
    };

    Some(Node { common, element })
}

fn parse_text_block(value: &Value) -> Option<Element> {
    let text = match value.get("text") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => return None,
    };
    Some(Element::TextBlock(TextBlock {
        text,
        style: parse_text_style(value),
        max_lines: value
            .get("maxLines")
            .and_then(Value::as_u64)
            .filter(|lines| *lines > 0)
            .map(|lines| lines.min(1000) as u32),
        wrap: boolean(value, "wrap", false),
    }))
}

fn parse_rich_text_block(value: &Value) -> Option<Element> {
    let runs = array(value, "inlines")
        .iter()
        .filter_map(|inline| match inline {
            Value::String(text) => Some(TextRun {
                text: text.clone(),
                ..Default::default()
            }),
            Value::Object(_) if inline.get("type").and_then(Value::as_str) == Some("TextRun") => {
                Some(TextRun {
                    text: string(inline, "text")?,
                    style: parse_text_style(inline),
                    italic: boolean(inline, "italic", false),
                    strikethrough: boolean(inline, "strikethrough", false),
                    underline: boolean(inline, "underline", false),
                    select_action: inline.get("selectAction").and_then(parse_action),
                })
            }
            _ => None,
        })
        .collect();
    Some(Element::RichTextBlock(runs))
}

fn parse_image(value: &Value) -> Option<Image> {
    let url = string(value, "url").filter(|url| !url.trim().is_empty())?;
    // The spec allows "pixelWidth"/"pixelHeight" too, from older versions
    Some(Image {
        url,
        alt_text: string(value, "altText").filter(|text| !text.trim().is_empty()),
        size: parse_enum(value.get("size")),
        style: parse_enum(value.get("style")),
        width: parse_pixels(value.get("width")).or_else(|| parse_pixels(value.get("pixelWidth"))),
        height: parse_pixels(value.get("height")).or_else(|| parse_pixels(value.get("pixelHeight"))),
        select_action: parse_select_action(value),
    })
}

fn parse_container(value: &Value, items_key: &str) -> Container {
    Container {
        items: parse_nodes(array(value, items_key)),
        style: parse_optional_enum(value.get("style")),
        vertical_alignment: parse_enum(value.get("verticalContentAlignment")),
        select_action: parse_select_action(value),
    }
}

fn parse_column(value: &Value) -> Column {
    Column {
        common: parse_common(value),
        width: parse_column_width(value.get("width")),
        container: parse_container(value, "items"),
    }
}

fn parse_table(value: &Value) -> Table {
    Table {
        columns: array(value, "columns")
            .iter()
            .map(|column| parse_column_width(column.get("width")))
            .collect(),
        rows: array(value, "rows")
            .iter()
            .map(|row| TableRow {
                style: parse_optional_enum(row.get("style")),
                cells: array(row, "cells").iter().map(|cell| parse_container(cell, "items")).collect(),
            })
            .collect(),
        first_row_as_header: boolean(value, "firstRowAsHeader", true),
        show_grid_lines: boolean(value, "showGridLines", true),
        grid_style: parse_optional_enum(value.get("gridStyle")),
    }
}

fn parse_select_action(value: &Value) -> Option<Box<Action>> {
    value.get("selectAction").and_then(parse_action).map(Box::new)
}

pub fn parse_actions(values: &[Value]) -> Vec<Action> {
    values.iter().filter_map(parse_action).collect()
}

pub fn parse_action(value: &Value) -> Option<Action> {
    let type_name = value.get("type")?.as_str()?.to_string();
    let title = string(value, "title").unwrap_or_default();
    let action = match type_name.as_str() {
        "Action.OpenUrl" => string(value, "url").map(|url| Action::OpenUrl { title, url }),
        "Action.Submit" => Some(Action::Submit { title }),
        "Action.Execute" => Some(Action::Execute { title }),
        "Action.ShowCard" => value
            .get("card")
            .filter(|card| card.is_object())
            .map(|card| Action::ShowCard { title, card: Box::new(parse_card(card)) }),
        "Action.ToggleVisibility" => Some(Action::ToggleVisibility {
            title,
            target_elements: array(value, "targetElements")
                .iter()
                .filter_map(|target| match target {
                    Value::String(id) => Some(id.clone()),
                    _ => string(target, "elementId"),
                })
                .collect(),
        }),
        _ => None,
    };
    Some(action.unwrap_or(Action::Unknown { type_name }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(value: Value) -> Option<Node> {
        parse_node(&value)
    }

    #[test]
    fn unknown_element_does_not_fail_its_siblings() {
        let card = parse_card(&json!({
            "type": "AdaptiveCard",
            "body": [
                {"type": "TextBlock", "text": "before"},
                {"type": "Input.Text", "id": "note"},
                {"type": "Image"},
                {"type": "TextBlock", "text": "after"}
            ]
        }));
        assert_eq!(card.body.len(), 4);
        assert!(matches!(&card.body[0].element, Element::TextBlock(text) if text.text == "before"));
        assert!(matches!(&card.body[1].element, Element::Unknown { type_name, fallback: None } if type_name == "Input.Text"));
        // An Image without a url is malformed, so it's unknown too
        assert!(matches!(&card.body[2].element, Element::Unknown { type_name, .. } if type_name == "Image"));
        assert!(matches!(&card.body[3].element, Element::TextBlock(text) if text.text == "after"));
    }

    #[test]
    fn unknown_element_uses_its_fallback() {
        let parsed = node(json!({
            "type": "Carousel",
            "fallback": {"type": "TextBlock", "text": "Fallback text"}
        }))
        .unwrap();
        let Element::Unknown { fallback: Some(fallback), .. } = parsed.element else {
            panic!("expected a fallback: {parsed:?}");
        };
        assert!(matches!(fallback.element, Element::TextBlock(text) if text.text == "Fallback text"));

        assert_eq!(node(json!({"type": "Carousel", "fallback": "drop"})), None);
        assert_eq!(node(json!({"type": "Carousel", "fallback": "DROP"})), None);
    }

    #[test]
    fn hidden_elements_are_kept_but_not_shown() {
        let parsed = node(json!({"type": "TextBlock", "text": "", "isVisible": false})).unwrap();
        assert!(!parsed.common.is_visible);
        assert!(!parsed.common.shows_at(WidthClass::Standard));
    }

    #[test]
    fn target_width_filters_per_width_class() {
        let at_least = node(json!({"type": "TextBlock", "text": "x", "targetWidth": "atLeast:narrow"})).unwrap();
        assert!(!at_least.common.shows_at(WidthClass::VeryNarrow));
        assert!(at_least.common.shows_at(WidthClass::Narrow));
        assert!(at_least.common.shows_at(WidthClass::Wide));

        let at_most = node(json!({"type": "TextBlock", "text": "x", "targetWidth": "AtMost:VeryNarrow"})).unwrap();
        assert!(at_most.common.shows_at(WidthClass::VeryNarrow));
        assert!(!at_most.common.shows_at(WidthClass::Narrow));

        let exactly = node(json!({"type": "TextBlock", "text": "x", "targetWidth": "standard"})).unwrap();
        assert!(exactly.common.shows_at(WidthClass::Standard));
        assert!(!exactly.common.shows_at(WidthClass::Wide));

        // A target we can't read doesn't hide the element
        let unknown = node(json!({"type": "TextBlock", "text": "x", "targetWidth": "huge"})).unwrap();
        assert!(unknown.common.shows_at(WidthClass::VeryNarrow));

        assert_eq!(WidthClass::from_width(200.0), WidthClass::VeryNarrow);
        assert_eq!(WidthClass::from_width(400.0), WidthClass::Narrow);
        assert_eq!(WidthClass::from_width(560.0), WidthClass::Standard);
        assert_eq!(WidthClass::from_width(900.0), WidthClass::Wide);
    }

    #[test]
    fn enums_are_case_insensitive_with_defaults() {
        let parsed = node(json!({
            "type": "TextBlock",
            "text": "x",
            "size": "ExtraLarge",
            "weight": "BOLDER",
            "color": "Attention",
            "spacing": "extraLarge",
            "horizontalAlignment": "Right"
        }))
        .unwrap();
        let Element::TextBlock(text) = parsed.element else { panic!() };
        assert_eq!(text.style.size, FontSize::ExtraLarge);
        assert_eq!(text.style.weight, FontWeight::Bolder);
        assert_eq!(text.style.color, TextColor::Attention);
        assert_eq!(parsed.common.spacing, Spacing::ExtraLarge);
        assert_eq!(parsed.common.horizontal_alignment, HorizontalAlignment::Right);

        let parsed = node(json!({"type": "TextBlock", "text": "x", "size": "gigantic", "color": 3})).unwrap();
        let Element::TextBlock(text) = parsed.element else { panic!() };
        assert_eq!(text.style.size, FontSize::Default);
        assert_eq!(text.style.color, TextColor::Default);
    }

    #[test]
    fn column_widths() {
        let width = |value: Value| parse_column_width(Some(&value));
        assert_eq!(width(json!("auto")), ColumnWidth::Auto);
        assert_eq!(width(json!("Stretch")), ColumnWidth::Stretch);
        assert_eq!(width(json!("50px")), ColumnWidth::Px(50.0));
        assert_eq!(width(json!(2)), ColumnWidth::Weight(2.0));
        assert_eq!(width(json!("5")), ColumnWidth::Weight(5.0));
        assert_eq!(width(json!("-1")), ColumnWidth::Stretch);
        assert_eq!(width(json!("wat")), ColumnWidth::Stretch);
        assert_eq!(parse_column_width(None), ColumnWidth::Stretch);
    }

    #[test]
    fn pixel_sizes() {
        assert_eq!(parse_pixels(Some(&json!("24px"))), Some(24.0));
        assert_eq!(parse_pixels(Some(&json!("24PX"))), Some(24.0));
        assert_eq!(parse_pixels(Some(&json!(24))), Some(24.0));
        assert_eq!(parse_pixels(Some(&json!("auto"))), None);
        assert_eq!(parse_pixels(Some(&json!("24"))), None);
        assert_eq!(parse_pixels(Some(&json!("-4px"))), None);
    }

    #[test]
    fn actions() {
        let actions = parse_actions(&[
            json!({"type": "Action.OpenUrl", "title": "View", "url": "https://example.com"}),
            json!({"type": "Action.Submit", "title": "Comment", "data": {}}),
            json!({"type": "Action.ShowCard", "title": "Add note", "card": {"type": "AdaptiveCard", "body": []}}),
            json!({"type": "Action.ToggleVisibility", "targetElements": ["a", {"elementId": "b"}]}),
            json!({"type": "Action.Popover"}),
            json!({"type": "Action.OpenUrl", "title": "No url"}),
        ]);
        assert_eq!(actions[0], Action::OpenUrl { title: "View".into(), url: "https://example.com".into() });
        assert_eq!(actions[1], Action::Submit { title: "Comment".into() });
        assert!(matches!(&actions[2], Action::ShowCard { title, .. } if title == "Add note"));
        assert!(matches!(&actions[3], Action::ToggleVisibility { target_elements, .. } if target_elements == &["a", "b"]));
        assert!(matches!(&actions[4], Action::Unknown { type_name } if type_name == "Action.Popover"));
        assert!(matches!(&actions[5], Action::Unknown { .. }));
    }
}
