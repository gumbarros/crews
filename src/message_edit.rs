// Editing a message I sent: its HTML back into a draft (text plus styled ranges) for the message
// box, and the draft out again as the message's new content. What the box can't show (the quote
// of a reply, images) is kept aside and goes back out unchanged around the edited text.
use crate::api::{self, MentionEntry};
use crate::draft::{DraftReply, DraftText, Outgoing, Span, SpanKind};
use crate::message_kind::MessageKind;
use ego_tree::NodeRef;
use regex::Regex;
use scraper::{ElementRef, Html, Node};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editable {
    pub draft: DraftText,
    // The quote a reply starts with, as it was sent, and its properties.qtdMsgs
    reply: Option<(String, String)>,
    images: Vec<String>,
    ams_references: Vec<String>,
}

impl Editable {
    // Only my own messages, sent and not deleted, written as HTML the message box can hold
    pub fn of(message: &api::Message, me_id: &str) -> Option<Editable> {
        let mine = message.from.as_deref() == Some(&format!("8:orgid:{}", me_id));
        let sent = message.id.as_deref().is_some_and(|id| id.parse::<u64>().is_ok());
        let deleted = message.properties.as_ref().is_some_and(|properties| properties.deletetime != 0 || properties.systemdelete);
        if !mine || !sent || deleted || MessageKind::of(message) != MessageKind::Html {
            return None;
        }
        let mentions = message.properties.as_ref().and_then(|properties| properties.mentions.as_deref()).unwrap_or_default();
        from_html(message.content.as_deref()?, mentions)
    }

    // The message's new content: the edited text between the kept quote and images
    pub fn content(&self, text: &DraftText) -> Outgoing {
        let Outgoing { html, mentions } = text.to_html();
        let quote = self.reply.as_ref().map_or("", |(html, _)| html.as_str());
        Outgoing { html: format!("{quote}{html}{}", self.images.concat()), mentions }
    }

    pub fn quoted_messages(&self) -> Option<&str> {
        self.reply.as_ref().map(|(_, quoted)| quoted.as_str())
    }

    pub fn ams_references(&self) -> &[String] {
        &self.ams_references
    }
}

// A message of mine open in a conversation's message box
#[derive(Debug)]
pub struct EditSession {
    pub message: api::Message,
    pub editable: Editable,
    // What the box held before, back once the edit is saved or cancelled
    pub set_aside: Option<crate::draft::Draft>,
    pub subject: Option<String>,
}

// The newest message I can edit, or None when the newest of mine can't be. Messages that come
// as they're sent, newest first or not: a message's id is when it arrived.
pub fn newest_editable<'a>(
    messages: impl Iterator<Item = &'a api::Message>,
    me_id: &str,
) -> Option<(&'a api::Message, Editable)> {
    let from_me = format!("8:orgid:{}", me_id);
    let newest = messages
        .filter(|message| message.from.as_deref() == Some(&from_me) && MessageKind::of(message).is_user_message())
        .filter(|message| !message.properties.as_ref().is_some_and(|properties| properties.deletetime != 0 || properties.systemdelete))
        .filter_map(|message| Some((message.id.as_deref()?.parse::<u64>().ok()?, message)))
        .max_by_key(|(id, _)| *id)?
        .1;
    Some((newest, Editable::of(newest, me_id)?))
}

// Turns the message's HTML into the draft it could have been typed as, or None when it holds
// something the message box can't (a table, a heading, a forwarded message…), which an edit
// would silently lose
pub fn from_html(html: &str, mentions: &[MentionEntry]) -> Option<Editable> {
    let fragment = Html::parse_fragment(html);
    let mut builder = Builder::new(mentions);
    let root = fragment.root_element();
    let mut children = root.children().peekable();
    // Only leading whitespace can come before the quote of a reply
    while children.peek().is_some_and(|node| node.value().as_text().is_some_and(|text| text.trim().is_empty())) {
        children.next();
    }
    if let Some(quote) = children.peek().and_then(|node| ElementRef::wrap(*node))
        && quote.value().name() == "blockquote"
        && quote.value().attr("itemtype") == Some("http://schema.skype.com/Reply")
    {
        builder.reply = Some((quote.html(), reply_of(quote).quoted_messages()));
        children.next();
    }
    for child in children {
        builder.node(child)?;
    }
    Some(builder.finish())
}

// Who and what a reply's quote quotes, read back from the quote DraftReply::to_html writes
fn reply_of(quote: ElementRef) -> DraftReply {
    let sender = quote.descendants().filter_map(ElementRef::wrap).find(|element| element.value().attr("itemprop") == Some("mri"));
    let preview = quote.descendants().filter_map(ElementRef::wrap).find(|element| element.value().attr("itemprop") == Some("preview"));
    DraftReply {
        message_id: quote.value().attr("itemid").unwrap_or_default().to_string(),
        sender_mri: sender.and_then(|sender| sender.value().attr("itemid")).unwrap_or_default().to_string(),
        sender_name: sender.map(|sender| sender.text().collect()).unwrap_or_default(),
        preview: preview.map(|preview| preview.text().collect()).unwrap_or_default(),
    }
}

// Characters markdown would read as formatting if the text went back out as typed
const MARKDOWN: &[char] = &['*', '_', '~', '`', '[', ']', '\\', '<', '>', '|', '#', '&'];

struct Builder<'m> {
    text: String,
    spans: Vec<Span>,
    mentions: &'m [MentionEntry],
    reply: Option<(String, String)>,
    images: Vec<String>,
    ams_references: Vec<String>,
    // Collapsed whitespace, written only once something follows it on the same line
    pending_space: bool,
    quote_depth: usize,
    // Inside a list item: the indentation its later lines take, and the marker its first line
    // still has to start with
    indent: String,
    marker: Option<String>,
    // Where the current line's text starts, after its quote and list marker
    content_start: usize,
}

impl<'m> Builder<'m> {
    fn new(mentions: &'m [MentionEntry]) -> Self {
        Builder {
            text: String::new(),
            spans: Vec::new(),
            mentions,
            reply: None,
            images: Vec::new(),
            ams_references: Vec::new(),
            pending_space: false,
            quote_depth: 0,
            indent: String::new(),
            marker: None,
            content_start: 0,
        }
    }

    fn at_line_start(&self) -> bool {
        self.text.is_empty() || self.text.ends_with('\n')
    }

    // What a line begins with: its quote, then its list marker or the indentation of the item
    fn start_line(&mut self) {
        if !self.at_line_start() {
            return;
        }
        for _ in 0..self.quote_depth {
            self.text.push_str("> ");
        }
        match self.marker.take() {
            Some(marker) => {
                let outer = self.indent.len() - marker.len();
                self.text.push_str(&" ".repeat(outer));
                self.text.push_str(&marker);
            }
            None => self.text.push_str(&self.indent),
        }
        self.content_start = self.text.len();
    }

    fn end_line(&mut self) {
        self.pending_space = false;
        let end = self.text.trim_end_matches(' ').len().max(self.content_start);
        self.text.truncate(end);
        for span in &mut self.spans {
            span.range = span.range.start.min(end)..span.range.end.min(end);
        }
        if !self.at_line_start() {
            self.text.push('\n');
        }
    }

    fn write(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.start_line();
        if std::mem::take(&mut self.pending_space) && !self.line_is_empty() {
            self.text.push(' ');
        }
        let start = self.text.len();
        self.text.push_str(text);
        // Text that reads as markdown goes back out as it reads, not formatted
        let line_start = start == self.content_start;
        let trimmed = text.trim_start();
        let digits = trimmed.len() - trimmed.trim_start_matches(|char: char| char.is_ascii_digit()).len();
        let block_marker = line_start
            && (trimmed.starts_with("- ")
                || trimmed.starts_with("+ ")
                || trimmed.starts_with("```")
                || (digits > 0 && (trimmed[digits..].starts_with(". ") || trimmed[digits..].starts_with(") "))));
        if block_marker || text.contains(MARKDOWN) {
            self.spans.push(Span { range: start..self.text.len(), kind: SpanKind::Literal });
        }
    }

    // Nothing but the quote, indentation or list marker on the line so far
    fn line_is_empty(&self) -> bool {
        self.at_line_start() || self.text.len() == self.content_start
    }

    // Text as a browser lays it out: runs of whitespace are one space, none at the start of a line
    fn text_node(&mut self, text: &str) {
        let words: Vec<&str> = text.split(|char: char| char.is_ascii_whitespace()).filter(|word| !word.is_empty()).collect();
        if text.starts_with(|char: char| char.is_ascii_whitespace()) {
            self.pending_space = true;
        }
        let collapsed = words.join(" ").replace('\u{a0}', " ");
        let collapsed = if self.line_is_empty() { collapsed.trim_start() } else { collapsed.as_str() };
        self.write(collapsed);
        if !words.is_empty() && text.ends_with(|char: char| char.is_ascii_whitespace()) {
            self.pending_space = true;
        }
    }

    fn styled(&mut self, kind: SpanKind, element: ElementRef) -> Option<()> {
        if std::mem::take(&mut self.pending_space) && !self.line_is_empty() {
            self.start_line();
            self.text.push(' ');
        }
        let start = self.text.len();
        self.children(element)?;
        // A space the styled text ends with is styled too, so "bold and <b><i>italic</i></b>" stays one bold
        if std::mem::take(&mut self.pending_space) && !self.line_is_empty() {
            self.text.push(' ');
        }
        if self.text.len() > start {
            self.spans.push(Span { range: start..self.text.len(), kind });
        }
        Some(())
    }

    fn piece(&mut self, kind: SpanKind, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.start_line();
        if std::mem::take(&mut self.pending_space) && !self.line_is_empty() {
            self.text.push(' ');
        }
        let start = self.text.len();
        self.text.push_str(text);
        // Teams sends a name as one mention per word: the words of one person are one mention
        if let SpanKind::Mention { mri, .. } = &kind
            && let Some(last) = self.spans.last_mut()
            && let SpanKind::Mention { mri: last_mri, name } = &mut last.kind
            && last_mri == mri
            && self.text[last.range.end..start].trim().is_empty()
        {
            last.range.end = self.text.len();
            *name = self.text[last.range.clone()].to_string();
            return;
        }
        self.spans.push(Span { range: start..self.text.len(), kind });
    }

    fn children(&mut self, element: ElementRef) -> Option<()> {
        for child in element.children() {
            self.node(child)?;
        }
        Some(())
    }

    fn block(&mut self, element: ElementRef) -> Option<()> {
        self.end_line();
        let start = self.text.len();
        self.children(element)?;
        // An empty paragraph is an empty line
        if self.text.len() == start && self.marker.is_none() {
            self.start_line();
            self.text.push('\n');
        }
        self.end_line();
        Some(())
    }

    fn node(&mut self, node: NodeRef<Node>) -> Option<()> {
        match node.value() {
            Node::Text(text) => {
                self.text_node(text);
                Some(())
            }
            Node::Element(_) => self.element(ElementRef::wrap(node)?),
            _ => Some(()),
        }
    }

    fn element(&mut self, element: ElementRef) -> Option<()> {
        let value = element.value();
        let itemtype = value.attr("itemtype").unwrap_or_default();
        match value.name() {
            "p" | "div" => self.block(element),
            "br" => {
                self.start_line();
                self.pending_space = false;
                self.text.push('\n');
                Some(())
            }
            "strong" | "b" => self.styled(SpanKind::Bold, element),
            "i" | "em" => self.styled(SpanKind::Italic, element),
            "u" => self.styled(SpanKind::Underline, element),
            "s" | "strike" | "del" => self.styled(SpanKind::Strikethrough, element),
            "code" => {
                self.piece(SpanKind::InlineCode, &element.text().collect::<String>().replace('\u{a0}', " "));
                Some(())
            }
            "a" => {
                let href = value.attr("href").unwrap_or_default();
                if !(href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:")) {
                    return self.children(element);
                }
                let text: String = element.text().collect();
                self.piece(SpanKind::Link(href.to_string()), text.split_whitespace().collect::<Vec<_>>().join(" ").as_str());
                Some(())
            }
            "span" if itemtype == "http://schema.skype.com/Mention" => {
                let itemid = value.attr("itemid").unwrap_or_default();
                let name: String = element.text().collect::<String>().replace('\u{a0}', " ").trim().to_string();
                match self.mentions.iter().find(|mention| mention.itemid == itemid) {
                    Some(mention) => self.piece(SpanKind::Mention { mri: mention.mri.clone(), name: name.clone() }, &name),
                    None => self.text_node(&name),
                }
                Some(())
            }
            "emoji" => {
                self.write(value.attr("alt").unwrap_or_default());
                Some(())
            }
            "img" if itemtype == "http://schema.skype.com/Emoji" => {
                self.write(value.attr("alt").unwrap_or_default());
                Some(())
            }
            "img" => {
                static OBJECT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/objects/([^/]+)/views/").unwrap());
                if let Some(object) = value.attr("src").and_then(|src| OBJECT.captures(src)) {
                    self.ams_references.push(object[1].to_string());
                }
                self.images.push(format!("<p>{}</p>", element.html()));
                Some(())
            }
            "pre" => {
                // Code can't sit inside a quote or a list item in the message box
                if self.quote_depth > 0 || !self.indent.is_empty() {
                    return None;
                }
                let mut code = String::new();
                for descendant in element.descendants() {
                    match descendant.value() {
                        Node::Text(text) => code.push_str(&text.replace('\u{a0}', " ")),
                        Node::Element(child) if child.name() == "br" => code.push('\n'),
                        _ => {}
                    }
                }
                let code = code.trim_end_matches('\n');
                self.end_line();
                let start = self.text.len();
                self.text.push_str(code);
                self.spans.push(Span { range: start..self.text.len(), kind: SpanKind::CodeBlock });
                self.text.push('\n');
                Some(())
            }
            "blockquote" if itemtype.is_empty() => {
                self.end_line();
                self.quote_depth += 1;
                let result = self.children(element);
                self.quote_depth -= 1;
                self.end_line();
                result
            }
            "ul" | "ol" => {
                let ordered = value.name() == "ol";
                let mut number: usize = value.attr("start").and_then(|start| start.parse().ok()).unwrap_or(1);
                self.end_line();
                for item in element.children().filter_map(ElementRef::wrap).filter(|child| child.value().name() == "li") {
                    let marker = if ordered { format!("{number}. ") } else { "- ".to_string() };
                    number += 1;
                    let outer = std::mem::replace(&mut self.indent, String::new());
                    self.indent = format!("{outer}{}", " ".repeat(marker.len()));
                    self.marker = Some(marker);
                    let result = self.children(item);
                    // An empty item still shows its marker
                    if self.marker.is_some() {
                        self.start_line();
                    }
                    self.indent = outer;
                    result?;
                    self.end_line();
                }
                Some(())
            }
            // What the message box has no way to write
            "table" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "hr" | "video" | "audio" | "iframe" | "blockquote" | "input"
            | "button" | "form" | "object" | "embed" | "svg" => None,
            _ => self.children(element),
        }
    }

    fn finish(mut self) -> Editable {
        let end = self.text.trim_end().len();
        self.text.truncate(end);
        for span in &mut self.spans {
            span.range = span.range.start.min(end)..span.range.end.min(end);
        }
        let draft = crate::draft::Draft::from(DraftText { text: self.text, spans: self.spans }).to_text();
        Editable { draft, reply: self.reply, images: self.images, ams_references: self.ams_references }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::Draft;

    fn mentions_of(outgoing: &Outgoing) -> Vec<MentionEntry> {
        let properties: api::MessageProperties =
            serde_json::from_value(serde_json::json!({ "mentions": outgoing.mentions })).unwrap();
        properties.mentions.unwrap_or_default()
    }

    fn span(text: &str, part: &str, kind: SpanKind) -> Span {
        let start = text.find(part).unwrap();
        Span { range: start..start + part.len(), kind }
    }

    // What's typed and sent comes back for editing as it was typed
    fn assert_round_trip(text: &str, spans: Vec<Span>) {
        let typed = Draft::from(DraftText { text: text.to_string(), spans }).to_text();
        let sent = typed.to_html();
        let editable = from_html(&sent.html, &mentions_of(&sent)).unwrap();
        assert_eq!(editable.draft, typed, "sent as {}", sent.html);
    }

    fn editable(html: &str) -> Editable {
        from_html(html, &[]).unwrap()
    }

    #[test]
    fn plain_lines_and_empty_lines_come_back() {
        assert_round_trip("hello world", vec![]);
        assert_round_trip("one\ntwo", vec![]);
        assert_round_trip("one\n\ntwo", vec![]);
    }

    #[test]
    fn styles_come_back() {
        let text = "some bold, italic, underlined and struck text";
        assert_round_trip(
            text,
            vec![
                span(text, "bold", SpanKind::Bold),
                span(text, "italic", SpanKind::Italic),
                span(text, "underlined", SpanKind::Underline),
                span(text, "struck", SpanKind::Strikethrough),
            ],
        );
        let text = "bold and italic";
        assert_round_trip(text, vec![span(text, "bold and italic", SpanKind::Bold), span(text, "italic", SpanKind::Italic)]);
    }

    #[test]
    fn a_mention_of_several_words_comes_back_as_one() {
        let text = "hi Ana Ruiz, look";
        let mention = SpanKind::Mention { mri: "8:orgid:3".to_string(), name: "Ana Ruiz".to_string() };
        assert_round_trip(text, vec![span(text, "Ana Ruiz", mention)]);
    }

    #[test]
    fn code_comes_back() {
        let text = "run `x` then";
        assert_round_trip("run x then", vec![span("run x then", "x", SpanKind::InlineCode)]);
        let text_block = "look:\nfn main() {\n    go();\n}\nok";
        assert_round_trip(text_block, vec![span(text_block, "fn main() {\n    go();\n}", SpanKind::CodeBlock)]);
        let _ = text;
    }

    #[test]
    fn links_come_back() {
        let text = "see the site now";
        assert_round_trip(text, vec![span(text, "the site", SpanKind::Link("https://example.com/a?b=1".to_string()))]);
    }

    #[test]
    fn lists_and_quotes_come_back() {
        assert_round_trip("- one\n- two\nafter", vec![]);
        assert_round_trip("1. one\n2. two", vec![]);
        assert_round_trip("- one\n  - inner\n- two", vec![]);
        assert_round_trip("> quoted\nanswer", vec![]);
    }

    #[test]
    fn text_that_reads_as_markdown_goes_back_out_as_it_reads() {
        let editable = editable("<p>2*3*4 and - not a list</p><p>1. not a list either</p>");
        assert_eq!(editable.draft.text, "2*3*4 and - not a list\n1. not a list either");
        let html = editable.content(&editable.draft).html;
        assert!(html.contains("2*3*4"), "{html}");
        assert!(!html.contains("<li>") && !html.contains("<em>"), "{html}");
    }

    #[test]
    fn reads_what_teams_web_sends() {
        assert_eq!(editable("<p>test message edited</p>").draft.text, "test message edited");
        assert_eq!(editable("<div>one<br>two</div>\n<div>three</div>").draft.text, "one\ntwo\nthree");
        assert_eq!(editable("<p>a&nbsp;&nbsp;b</p>").draft.text, "a  b");
        let mentions = vec![
            MentionEntry { itemid: "0".to_string(), mri: "8:orgid:7".to_string(), mention_type: Some("person".to_string()) },
            MentionEntry { itemid: "1".to_string(), mri: "8:orgid:7".to_string(), mention_type: Some("person".to_string()) },
        ];
        let html = r#"<p>Hi <span itemscope="" itemtype="http://schema.skype.com/Mention" itemid="0">Tijn</span>&nbsp;<span itemscope="" itemtype="http://schema.skype.com/Mention" itemid="1">Vandenberg</span>!</p>"#;
        let draft = from_html(html, &mentions).unwrap().draft;
        assert_eq!(draft.text, "Hi Tijn Vandenberg!");
        assert_eq!(draft.spans, vec![Span { range: 3..18, kind: SpanKind::Mention { mri: "8:orgid:7".to_string(), name: "Tijn Vandenberg".to_string() } }]);
    }

    #[test]
    fn keeps_the_quote_of_a_reply_and_images_around_the_text() {
        let quote = r#"<blockquote itemscope itemtype="http://schema.skype.com/Reply" itemid="1790000000000"><strong itemprop="mri" itemid="8:orgid:ana">Ana</strong><span itemprop="time" itemid="1790000000000"></span><p itemprop="preview">Hey there</p></blockquote>"#;
        let image = r#"<img src="https://eu-api.asm.skype.com/v1/objects/0-weu-d1-abc/views/imgo" itemtype="http://schema.skype.com/AMSImage" width="200" height="100" alt="image" id="0-weu-d1-abc" itemid="0-weu-d1-abc">"#;
        let editable = editable(&format!("{quote}<p>Sure</p><p>{image}</p>"));
        assert_eq!(editable.draft.text, "Sure");
        assert_eq!(editable.ams_references(), ["0-weu-d1-abc"]);
        assert_eq!(
            editable.quoted_messages(),
            Some(r#"[{"messageId":"1790000000000","sender":"8:orgid:ana","time":1790000000000}]"#)
        );
        let edited = DraftText { text: "Sure, later".to_string(), spans: vec![] };
        let html = editable.content(&edited).html;
        assert!(html.starts_with("<blockquote"), "{html}");
        assert!(html.contains("Sure, later") && html.contains("/objects/0-weu-d1-abc/views/imgo"), "{html}");
    }

    #[test]
    fn emoji_become_their_character() {
        let html = r#"<p>nice <img itemscope itemtype="http://schema.skype.com/Emoji" itemid="cool" src="x" alt="😎" title="Cool"> <emoji id="1f44d" alt="👍" title="Like"></emoji></p>"#;
        assert_eq!(editable(html).draft.text, "nice 😎 👍");
    }

    fn message(id: &str, from: &str, message_type: &str, deleted: bool) -> api::Message {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "from": format!("8:orgid:{from}"),
            "messagetype": message_type,
            "content": format!("<p>message {id}</p>"),
            "properties": { "deletetime": if deleted { "1" } else { "0" } },
        }))
        .unwrap()
    }

    #[test]
    fn up_edits_my_newest_message_written_by_hand() {
        let messages = [
            message("100", "me", "RichText/Html", false),
            message("400", "other", "RichText/Html", false),
            message("300", "me", "ThreadActivity/AddMember", false),
            message("200", "me", "RichText/Html", false),
        ];
        let (newest, editable) = newest_editable(messages.iter(), "me").unwrap();
        assert_eq!(newest.id.as_deref(), Some("200"));
        assert_eq!(editable.draft.text, "message 200");

        // A deleted one is skipped, one still being sent isn't mine to edit yet
        let messages = [message("100", "me", "RichText/Html", false), message("200", "me", "RichText/Html", true)];
        assert_eq!(newest_editable(messages.iter(), "me").unwrap().0.id.as_deref(), Some("100"));
        let messages = [message("100", "me", "RichText/Html", false), message("-1", "me", "RichText/Html", false)];
        assert_eq!(newest_editable(messages.iter(), "me").unwrap().0.id.as_deref(), Some("100"));
    }

    #[test]
    fn what_the_box_cant_write_is_not_editable() {
        assert!(from_html("<table><tr><td>a</td></tr></table>", &[]).is_none());
        assert!(from_html("<h1>Title</h1>", &[]).is_none());
        assert!(from_html(r#"<blockquote itemtype="http://schema.skype.com/Forward">x</blockquote>"#, &[]).is_none());
    }
}
