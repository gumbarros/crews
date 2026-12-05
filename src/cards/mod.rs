// Teams cards (RichText/Media_Card): bot and connector posts. The envelope is decoded, each
// attachment parsed into the Adaptive Card model (legacy cards are converted into it), and the
// model drawn natively. Whatever can't be drawn degrades to the card's text, never to raw JSON.

mod adaptive;
pub(crate) mod envelope;
mod host_style;
mod legacy;
mod markdown;
mod render;
mod text;

use adaptive::Card;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use xxhash_rust::xxh3::xxh3_64;

pub use render::view;

#[derive(Debug, Clone, Default)]
pub struct CardMessage {
    pub summary: Option<String>,
    pub cards: Vec<Card>,
    pub web_url: Option<String>,
}

impl CardMessage {
    pub fn parse(content: &str) -> CardMessage {
        let activity = match envelope::decode(content) {
            Ok(activity) => activity,
            Err(e) => {
                eprintln!("Error: {}", e);
                return CardMessage::default();
            }
        };

        let cards = activity
            .attachments
            .iter()
            .filter_map(|attachment| match attachment.content_type.as_str() {
                "application/vnd.microsoft.card.adaptive" => Some(adaptive::parse_card(&attachment.content)),
                "application/vnd.microsoft.card.hero" => Some(legacy::hero_card(&attachment.content, false)),
                "application/vnd.microsoft.card.thumbnail" => Some(legacy::hero_card(&attachment.content, true)),
                "application/vnd.microsoft.teams.card.o365connector" => {
                    Some(legacy::connector_card(&attachment.content))
                }
                _ => None,
            })
            .collect();

        CardMessage {
            summary: activity.summary,
            cards,
            web_url: activity.web_url,
        }
    }

    pub fn plain_text(&self) -> String {
        text::plain_text(self.summary.as_deref(), &self.cards)
    }
}

const CACHE_LIMIT: usize = 500;

static CACHE: LazyLock<Mutex<HashMap<u64, Arc<CardMessage>>>> = LazyLock::new(Default::default);

// The view runs every frame, so a card's content is decoded once and kept
pub fn parsed(content: &str) -> Arc<CardMessage> {
    let key = xxh3_64(content.as_bytes());
    if let Some(card) = CACHE.lock().unwrap().get(&key) {
        return card.clone();
    }

    let card = Arc::new(CardMessage::parse(content));
    let mut cache = CACHE.lock().unwrap();
    if cache.len() >= CACHE_LIMIT {
        cache.clear();
    }
    cache.insert(key, card.clone());
    card
}

#[cfg(test)]
mod tests {
    use super::*;
    use adaptive::{Action, Element, WidthClass};

    fn fixture(name: &str) -> CardMessage {
        let path = format!("{}/src/cards/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let activity: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        CardMessage::parse(&envelope::encode(&activity))
    }

    // Text of every TextBlock that shows at a width
    fn shown_texts(nodes: &[adaptive::Node], width: WidthClass, out: &mut Vec<String>) {
        for node in nodes.iter().filter(|node| node.common.shows_at(width)) {
            match &node.element {
                Element::TextBlock(text) => out.push(text.text.clone()),
                Element::Container(container) => shown_texts(&container.items, width, out),
                Element::ColumnSet(set) => {
                    for column in set.columns.iter().filter(|column| column.common.shows_at(width)) {
                        shown_texts(&column.container.items, width, out);
                    }
                }
                _ => {}
            }
        }
    }

    #[test]
    fn github_pr_card() {
        let message = fixture("github_pr.json");
        assert_eq!(message.cards.len(), 1);
        let card = &message.cards[0];
        assert!(card.full_width);
        assert_eq!(
            message.web_url.as_deref(),
            Some("https://contoso.ghe.com/contoso/webshop/pull/101")
        );
        assert!(message.plain_text().starts_with("PR #101 opened by @ada-park"));

        // "4 Files changed" shows once at every width
        for width in [WidthClass::VeryNarrow, WidthClass::Narrow, WidthClass::Standard, WidthClass::Wide] {
            let mut texts = Vec::new();
            shown_texts(&card.body, width, &mut texts);
            let files_changed = texts.iter().filter(|text| text.contains("Files  changed")).count();
            assert_eq!(files_changed, 1, "{width:?}");
            let has_additions = texts.iter().any(|text| text == "+120");
            assert_eq!(has_additions, width != WidthClass::VeryNarrow, "{width:?}");
        }

        let card_text = text::card_text(card);
        assert!(card_text.contains("Pull Request | contoso/webshop #101"), "{card_text}");
        assert!(!card_text.contains("]("), "{card_text}");
    }

    #[test]
    fn github_push_card_keeps_its_table() {
        let message = fixture("github_push.json");
        let card_text = text::card_text(&message.cards[0]);
        assert!(card_text.contains("2620bc3e WEB-123"), "{card_text}");
    }

    #[test]
    fn pagerduty_card() {
        let message = fixture("pagerduty.json");
        let card = &message.cards[0];
        // No summary: the text comes from the card, with its dates filled in
        let plain = message.plain_text();
        assert!(plain.starts_with("TRIGGERED #12"), "{plain}");
        assert!(!plain.contains("{{"), "{plain}");
        assert!(card.actions.iter().any(|action| matches!(action, Action::ShowCard { title, .. } if title == "Add Note")));
        assert!(card.actions.iter().any(|action| matches!(action, Action::Submit { title } if title == "Acknowledge")));
    }

    #[test]
    fn unknown_elements_and_attachments() {
        let message = fixture("unknown_fallback.json");
        // The receipt attachment isn't drawn, the adaptive one is
        assert_eq!(message.cards.len(), 1);
        let texts = text::card_text(&message.cards[0]);
        assert_eq!(texts, "Approval requested\nOpen the approval to see the pages\nRequested by Ada");
        assert_eq!(message.cards[0].body.len(), 4, "the dropped element is gone, the unknown one kept");
    }

    #[test]
    fn mixed_case_card() {
        let message = fixture("mixed_case.json");
        assert_eq!(message.plain_text(), "Status: all systems operational");
        let card = &message.cards[0];
        let Element::Container(container) = &card.body[1].element else { panic!() };
        assert_eq!(container.style, Some(adaptive::ContainerStyle::Emphasis));
        let Element::ColumnSet(set) = &container.items[0].element else { panic!() };
        let widths: Vec<_> = set.columns.iter().map(|column| column.width).collect();
        assert_eq!(
            widths,
            [
                adaptive::ColumnWidth::Auto,
                adaptive::ColumnWidth::Stretch,
                adaptive::ColumnWidth::Px(40.0),
                adaptive::ColumnWidth::Weight(2.0)
            ]
        );
    }

    #[test]
    fn broken_content_falls_back_to_text() {
        let message = CardMessage::parse("<URIObject>no swift</URIObject>");
        assert!(message.cards.is_empty());
        assert_eq!(message.plain_text(), "Card");
    }

    #[test]
    fn parsed_is_cached() {
        let content = fixture_content("hero.json");
        assert!(Arc::ptr_eq(&parsed(&content), &parsed(&content)));
    }

    fn fixture_content(name: &str) -> String {
        let path = format!("{}/src/cards/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        envelope::encode(&serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
    }
}
