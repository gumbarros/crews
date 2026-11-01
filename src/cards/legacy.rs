// Cards from before Adaptive Cards: hero/thumbnail cards and Office 365 connector cards. They're
// reduced to the Adaptive model, so there's one renderer for everything.

use super::adaptive::{
    Action, Card, Column, ColumnSet, ColumnWidth, Common, Container, Element, Fact, FontSize,
    FontWeight, Image, ImageSize, Node, Spacing, TextBlock, TextStyle,
};
use serde_json::Value;

fn string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn array<'v>(value: &'v Value, key: &str) -> &'v [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn node(element: Element) -> Node {
    Node {
        common: Common::default(),
        element,
    }
}

fn text(text: String, size: FontSize, weight: FontWeight, is_subtle: bool) -> Node {
    node(Element::TextBlock(TextBlock {
        text,
        style: TextStyle {
            size,
            weight,
            is_subtle,
            ..Default::default()
        },
        max_lines: None,
        wrap: true,
    }))
}

fn image(url: String, alt_text: Option<String>, size: ImageSize) -> Image {
    Image {
        url,
        alt_text,
        size,
        ..Default::default()
    }
}

// application/vnd.microsoft.card.hero and .thumbnail
pub fn hero_card(value: &Value, thumbnail: bool) -> Card {
    let mut body = Vec::new();
    let images: Vec<Image> = array(value, "images")
        .iter()
        .filter_map(|item| {
            let size = if thumbnail { ImageSize::Medium } else { ImageSize::Stretch };
            Some(image(string(item, "url")?, string(item, "alt"), size))
        })
        .collect();

    let mut texts = Vec::new();
    if let Some(title) = string(value, "title") {
        texts.push(text(title, FontSize::Large, FontWeight::Bolder, false));
    }
    if let Some(subtitle) = string(value, "subtitle") {
        texts.push(text(subtitle, FontSize::Default, FontWeight::Default, true));
    }
    if let Some(body_text) = string(value, "text") {
        texts.push(text(body_text, FontSize::Default, FontWeight::Default, false));
    }

    if thumbnail && !images.is_empty() {
        // A thumbnail card puts its image beside the text
        let image_column = Column {
            common: Common::default(),
            width: ColumnWidth::Auto,
            container: Container {
                items: images.into_iter().take(1).map(|image| node(Element::Image(image))).collect(),
                ..Default::default()
            },
        };
        let text_column = Column {
            common: Common::default(),
            width: ColumnWidth::Stretch,
            container: Container {
                items: texts,
                ..Default::default()
            },
        };
        body.push(node(Element::ColumnSet(ColumnSet {
            columns: vec![image_column, text_column],
            ..Default::default()
        })));
    } else {
        body.extend(images.into_iter().map(|image| node(Element::Image(image))));
        body.extend(texts);
    }

    Card {
        body,
        actions: array(value, "buttons").iter().filter_map(card_action).collect(),
        fallback_text: None,
        full_width: false,
    }
}

// A hero card button; only openUrl opens anything without a bot round-trip
fn card_action(value: &Value) -> Option<Action> {
    let title = string(value, "title").unwrap_or_default();
    let kind = value.get("type").and_then(Value::as_str).unwrap_or_default();
    Some(if kind.eq_ignore_ascii_case("openUrl") {
        Action::OpenUrl {
            title,
            url: string(value, "value")?,
        }
    } else {
        Action::Unknown {
            type_name: kind.to_string(),
        }
    })
}

// application/vnd.microsoft.teams.card.o365connector
pub fn connector_card(value: &Value) -> Card {
    let mut body = Vec::new();
    if let Some(title) = string(value, "title") {
        body.push(text(title, FontSize::Large, FontWeight::Bolder, false));
    }
    if let Some(card_text) = string(value, "text") {
        body.push(text(card_text, FontSize::Default, FontWeight::Default, false));
    }

    let mut actions: Vec<Action> = array(value, "potentialAction").iter().filter_map(connector_action).collect();

    for section in array(value, "sections") {
        let mut items = Vec::new();
        if let Some(title) = string(section, "title") {
            items.push(text(title, FontSize::Medium, FontWeight::Bolder, false));
        }

        let activity: Vec<Node> = [
            string(section, "activityTitle").map(|title| text(title, FontSize::Default, FontWeight::Bolder, false)),
            string(section, "activitySubtitle").map(|subtitle| text(subtitle, FontSize::Small, FontWeight::Default, true)),
            string(section, "activityText").map(|activity_text| text(activity_text, FontSize::Default, FontWeight::Default, false)),
        ]
        .into_iter()
        .flatten()
        .collect();

        match string(section, "activityImage") {
            Some(url) if !activity.is_empty() => {
                items.push(node(Element::ColumnSet(ColumnSet {
                    columns: vec![
                        Column {
                            common: Common::default(),
                            width: ColumnWidth::Auto,
                            container: Container {
                                items: vec![node(Element::Image(image(url, None, ImageSize::Small)))],
                                ..Default::default()
                            },
                        },
                        Column {
                            common: Common::default(),
                            width: ColumnWidth::Stretch,
                            container: Container {
                                items: activity,
                                ..Default::default()
                            },
                        },
                    ],
                    ..Default::default()
                })));
            }
            _ => items.extend(activity),
        }

        if let Some(section_text) = string(section, "text") {
            items.push(text(section_text, FontSize::Default, FontWeight::Default, false));
        }

        let facts: Vec<Fact> = array(section, "facts")
            .iter()
            .map(|fact| Fact {
                title: string(fact, "name").unwrap_or_default(),
                value: string(fact, "value").unwrap_or_default(),
            })
            .collect();
        if !facts.is_empty() {
            items.push(node(Element::FactSet(facts)));
        }

        let images: Vec<Image> = array(section, "images")
            .iter()
            .filter_map(|item| Some(image(string(item, "image")?, string(item, "title"), ImageSize::Medium)))
            .collect();
        if !images.is_empty() {
            items.push(node(Element::ImageSet {
                images,
                image_size: ImageSize::Medium,
            }));
        }

        actions.extend(array(section, "potentialAction").iter().filter_map(connector_action));

        if !items.is_empty() {
            body.push(Node {
                common: Common {
                    spacing: Spacing::Medium,
                    separator: !body.is_empty(),
                    ..Default::default()
                },
                element: Element::Container(Container {
                    items,
                    ..Default::default()
                }),
            });
        }
    }

    Card {
        body,
        actions,
        fallback_text: string(value, "summary"),
        full_width: false,
    }
}

// OpenUri opens its default target; the other kinds post back to the connector
fn connector_action(value: &Value) -> Option<Action> {
    let kind = value.get("@type").and_then(Value::as_str).unwrap_or_default();
    let title = string(value, "name").unwrap_or_default();
    if !kind.eq_ignore_ascii_case("OpenUri") {
        return Some(Action::Unknown {
            type_name: kind.to_string(),
        });
    }
    let targets = array(value, "targets");
    let url = targets
        .iter()
        .find(|target| string(target, "os").is_some_and(|os| os.eq_ignore_ascii_case("default")))
        .or_else(|| targets.first())
        .and_then(|target| string(target, "uri"))?;
    Some(Action::OpenUrl { title, url })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let path = format!("{}/src/cards/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let activity: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        activity["attachments"][0]["content"].clone()
    }

    fn texts(nodes: &[Node]) -> Vec<String> {
        let mut out = Vec::new();
        for node in nodes {
            match &node.element {
                Element::TextBlock(text) => out.push(text.text.clone()),
                Element::Container(container) => out.extend(texts(&container.items)),
                Element::ColumnSet(set) => {
                    for column in &set.columns {
                        out.extend(texts(&column.container.items));
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn hero_card_becomes_the_model() {
        let card = hero_card(&fixture("hero.json"), false);
        assert!(matches!(&card.body[0].element, Element::Image(image) if image.url.starts_with("https://")));
        assert_eq!(texts(&card.body), ["Deployment finished", "webshop · production", "Version **2026.1.3** is live."]);
        assert_eq!(
            card.actions,
            [
                Action::OpenUrl { title: "Open release".into(), url: "https://example.com/releases/2026.1.3".into() },
                Action::Unknown { type_name: "imBack".into() },
            ]
        );
    }

    #[test]
    fn thumbnail_card_puts_the_image_beside_the_text() {
        let card = hero_card(&fixture("hero.json"), true);
        assert!(matches!(&card.body[0].element, Element::ColumnSet(set) if set.columns.len() == 2));
    }

    #[test]
    fn connector_card_becomes_the_model() {
        let card = connector_card(&fixture("o365connector.json"));
        let all = texts(&card.body);
        assert_eq!(all[0], "Build failed");
        assert!(all.contains(&"Pipeline nightly-e2e".to_string()));
        let facts = card.body.iter().find_map(|node| match &node.element {
            Element::Container(container) => container.items.iter().find_map(|item| match &item.element {
                Element::FactSet(facts) => Some(facts.clone()),
                _ => None,
            }),
            _ => None,
        });
        assert_eq!(facts.unwrap()[0], Fact { title: "Branch".into(), value: "main".into() });
        assert_eq!(
            card.actions,
            [
                Action::OpenUrl { title: "Open build".into(), url: "https://ci.example.com/build/42".into() },
                Action::Unknown { type_name: "HttpPOST".into() },
            ]
        );
        assert_eq!(card.fallback_text.as_deref(), Some("Build failed on main"));
    }
}
