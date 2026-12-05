// The wrapper a card message arrives in: <URIObject><Swift b64="…"/></URIObject>, where the base64
// is a Bot Framework activity. Attachments stay raw JSON until they're dispatched on their content
// type, so one attachment of an unknown type can't fail the whole message.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use scraper::{Html, Selector};
use serde::Deserialize;
use serde_json::Value;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum CardError {
    MissingSwift,
    MissingB64,
    Base64(String),
    Json(String),
}

impl fmt::Display for CardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CardError::MissingSwift => write!(f, "Couldn't find the Swift tag in the card"),
            CardError::MissingB64 => write!(f, "Card is missing the b64 attribute"),
            CardError::Base64(e) => write!(f, "Card base64 is invalid: {e}"),
            CardError::Json(e) => write!(f, "Card JSON is invalid: {e}"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Activity {
    pub summary: Option<String>,
    pub attachments: Vec<RawAttachment>,
    // Where the card's subject lives (the card's metadata.webUrl), for the text fallback
    pub web_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawAttachment {
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub content: Value,
}

#[derive(Deserialize)]
struct RawActivity {
    summary: Option<String>,
    #[serde(default)]
    attachments: Vec<Value>,
}

pub fn decode(content: &str) -> Result<Activity, CardError> {
    let document = Html::parse_document(content);
    let selector = Selector::parse("Swift").unwrap();
    let swift = document.select(&selector).next().ok_or(CardError::MissingSwift)?;
    let b64 = swift.value().attr("b64").ok_or(CardError::MissingB64)?;

    let bytes = STANDARD
        .decode(b64.trim())
        .map_err(|e| CardError::Base64(e.to_string()))?;
    let raw: RawActivity =
        serde_json::from_slice(&bytes).map_err(|e| CardError::Json(e.to_string()))?;

    // An attachment that isn't even an object is skipped, not fatal
    let attachments: Vec<RawAttachment> = raw
        .attachments
        .into_iter()
        .filter_map(|attachment| serde_json::from_value(attachment).ok())
        .collect();

    let web_url = attachments.iter().find_map(|attachment| {
        attachment
            .content
            .pointer("/metadata/webUrl")
            .and_then(Value::as_str)
            .map(str::to_string)
    });

    Ok(Activity {
        summary: raw.summary.filter(|summary| !summary.trim().is_empty()),
        attachments,
        web_url,
    })
}

// The content of a card message, for tests and the demo
#[cfg(any(test, feature = "demo"))]
pub fn encode(activity: &Value) -> String {
    format!(
        r#"<URIObject type="SWIFT.1" url_thumbnail="x"><Title>Card</Title><Swift b64="{}"/></URIObject>"#,
        STANDARD.encode(activity.to_string())
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn valid_swift_decodes_to_an_activity() {
        let content = encode(&json!({
            "summary": "PR opened",
            "attachments": [
                {"contentType": "application/vnd.microsoft.card.adaptive",
                 "content": {"type": "AdaptiveCard", "metadata": {"webUrl": "https://example.com/pr"}}},
                "not an attachment"
            ]
        }));
        let activity = decode(&content).unwrap();
        assert_eq!(activity.summary.as_deref(), Some("PR opened"));
        assert_eq!(activity.attachments.len(), 1);
        assert_eq!(activity.attachments[0].content_type, "application/vnd.microsoft.card.adaptive");
        assert_eq!(activity.web_url.as_deref(), Some("https://example.com/pr"));
    }

    #[test]
    fn broken_envelopes_are_errors() {
        assert_eq!(decode("<URIObject></URIObject>").unwrap_err(), CardError::MissingSwift);
        assert_eq!(decode("<URIObject><Swift/></URIObject>").unwrap_err(), CardError::MissingB64);
        assert!(matches!(
            decode(r#"<URIObject><Swift b64="!!!"/></URIObject>"#).unwrap_err(),
            CardError::Base64(_)
        ));
        let not_json = STANDARD.encode("not json");
        assert!(matches!(
            decode(&format!(r#"<URIObject><Swift b64="{not_json}"/></URIObject>"#)).unwrap_err(),
            CardError::Json(_)
        ));
    }
}
