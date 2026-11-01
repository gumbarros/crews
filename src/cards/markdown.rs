// The markdown subset Adaptive Cards allow in TextBlock and Fact values: **bold**, _italic_,
// [label](url), "- "/"1." lists and blank-line paragraphs. It's parsed into styled runs, which
// render.rs turns into iced spans; keeping runs plain makes them testable without a UI.

use markdown_it::parser::core::Root;
use markdown_it::parser::inline::{Text, TextSpecial};
use markdown_it::plugins::cmark::block::code::CodeBlock;
use markdown_it::plugins::cmark::block::fence::CodeFence;
use markdown_it::plugins::cmark::block::heading::ATXHeading;
use markdown_it::plugins::cmark::block::hr::ThematicBreak;
use markdown_it::plugins::cmark::block::lheading::SetextHeader;
use markdown_it::plugins::cmark::block::list::{BulletList, ListItem, OrderedList};
use markdown_it::plugins::cmark::inline::autolink::Autolink;
use markdown_it::plugins::cmark::inline::backticks::CodeInline;
use markdown_it::plugins::cmark::inline::emphasis::{Em, Strong};
use markdown_it::plugins::cmark::inline::link::Link;
use markdown_it::plugins::cmark::inline::newline::{Hardbreak, Softbreak};
use markdown_it::{MarkdownIt, Node};
use std::sync::LazyLock;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl Run {
    fn same_style(&self, other: &Run) -> bool {
        self.bold == other.bold
            && self.italic == other.italic
            && self.code == other.code
            && self.link == other.link
    }
}

// cmark only: no linkify (bots link what they mean to) and no tables or raw HTML
static PARSER: LazyLock<MarkdownIt> = LazyLock::new(|| {
    let mut md = MarkdownIt::new();
    markdown_it::plugins::cmark::add(&mut md);
    md
});

pub fn runs(markdown: &str) -> Vec<Run> {
    let root = PARSER.parse(markdown);
    let mut builder = Builder::default();
    builder.blocks(&root, 0);
    builder.runs
}

// The text a reader sees, with links reduced to their label
pub fn to_plain(markdown: &str) -> String {
    runs(markdown).into_iter().map(|run| run.text).collect()
}

#[derive(Default)]
struct Builder {
    runs: Vec<Run>,
    style: Run,
}

impl Builder {
    fn push(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.runs.last_mut()
            && last.same_style(&self.style)
        {
            last.text.push_str(text);
            return;
        }
        self.runs.push(Run {
            text: text.to_string(),
            ..self.style.clone()
        });
    }

    fn plain(&mut self, text: &str) {
        let style = std::mem::take(&mut self.style);
        self.push(text);
        self.style = style;
    }

    fn ends_with_newline(&self) -> bool {
        self.runs.last().is_none_or(|run| run.text.ends_with('\n'))
    }

    // Separates a block from the one before it
    fn block_break(&mut self, blank_line: bool) {
        if self.runs.is_empty() {
            return;
        }
        if !self.ends_with_newline() {
            self.plain("\n");
        }
        if blank_line && !self.runs.last().is_some_and(|run| run.text.ends_with("\n\n")) {
            self.plain("\n");
        }
    }

    fn blocks(&mut self, node: &Node, depth: usize) {
        for child in &node.children {
            self.block(child, depth);
        }
    }

    fn block(&mut self, node: &Node, depth: usize) {
        if node.is::<Root>() {
            self.blocks(node, depth);
        } else if node.is::<BulletList>() || node.is::<OrderedList>() {
            self.block_break(depth == 0);
            let start = node.cast::<OrderedList>().map(|list| list.start);
            for (index, item) in node.children.iter().filter(|item| item.is::<ListItem>()).enumerate() {
                if index > 0 {
                    self.block_break(false);
                }
                let indent = "    ".repeat(depth);
                let marker = match start {
                    Some(start) => format!("{indent}{}. ", start as usize + index),
                    None => format!("{indent}• "),
                };
                self.plain(&marker);
                let mut after_block = false;
                for child in &item.children {
                    // A tight item holds its text directly, a loose one in paragraphs
                    if is_inline(child) {
                        self.inline(child);
                        continue;
                    }
                    if after_block && !(child.is::<BulletList>() || child.is::<OrderedList>()) {
                        self.block_break(false);
                    }
                    after_block = true;
                    if child.is::<BulletList>() || child.is::<OrderedList>() {
                        self.block(child, depth + 1);
                    } else {
                        self.inline_or_block(child, depth + 1);
                    }
                }
            }
        } else if node.is::<ATXHeading>() || node.is::<SetextHeader>() {
            self.block_break(true);
            let bold = std::mem::replace(&mut self.style.bold, true);
            self.inlines(node);
            self.style.bold = bold;
        } else if let Some(code) = node.cast::<CodeBlock>() {
            self.block_break(true);
            self.code(code.content.trim_end());
        } else if let Some(code) = node.cast::<CodeFence>() {
            self.block_break(true);
            self.code(code.content.trim_end());
        } else if node.is::<ThematicBreak>() {
            self.block_break(true);
            self.plain("———");
        } else if node.children.iter().any(|child| is_inline(child)) {
            // Paragraphs, and anything else holding text
            self.block_break(true);
            self.inlines(node);
        } else {
            // Blockquotes and other wrappers
            self.blocks(node, depth);
        }
    }

    // A list item's paragraph is tight: no blank line before it
    fn inline_or_block(&mut self, node: &Node, depth: usize) {
        if node.children.iter().any(is_inline) {
            self.inlines(node);
        } else {
            self.block(node, depth);
        }
    }

    fn code(&mut self, text: &str) {
        let code = std::mem::replace(&mut self.style.code, true);
        self.push(text);
        self.style.code = code;
    }

    fn inlines(&mut self, node: &Node) {
        for child in &node.children {
            self.inline(child);
        }
    }

    fn inline(&mut self, node: &Node) {
        if let Some(text) = node.cast::<Text>() {
            self.push(&text.content);
        } else if let Some(special) = node.cast::<TextSpecial>() {
            self.push(&special.content);
        } else if node.is::<Softbreak>() || node.is::<Hardbreak>() {
            self.push("\n");
        } else if node.is::<Strong>() {
            let bold = std::mem::replace(&mut self.style.bold, true);
            self.inlines(node);
            self.style.bold = bold;
        } else if node.is::<Em>() {
            let italic = std::mem::replace(&mut self.style.italic, true);
            self.inlines(node);
            self.style.italic = italic;
        } else if node.is::<CodeInline>() {
            let code = std::mem::replace(&mut self.style.code, true);
            self.inlines(node);
            self.style.code = code;
        } else if let Some(link) = node.cast::<Link>() {
            let previous = self.style.link.replace(link.url.clone());
            self.inlines(node);
            self.style.link = previous;
        } else if let Some(link) = node.cast::<Autolink>() {
            let previous = self.style.link.replace(link.url.clone());
            self.inlines(node);
            self.style.link = previous;
        } else {
            // Images and anything else: keep the text inside
            self.inlines(node);
        }
    }
}

fn is_inline(node: &Node) -> bool {
    node.is::<Text>()
        || node.is::<TextSpecial>()
        || node.is::<Strong>()
        || node.is::<Em>()
        || node.is::<Link>()
        || node.is::<Autolink>()
        || node.is::<CodeInline>()
        || node.is::<Softbreak>()
        || node.is::<Hardbreak>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Run {
        Run { text: text.into(), ..Default::default() }
    }

    #[test]
    fn bold_italic_and_links() {
        assert_eq!(
            runs("**Bold** and _it_ [label](https://example.com)"),
            [
                Run { bold: true, ..run("Bold") },
                run(" and "),
                Run { italic: true, ..run("it") },
                run(" "),
                Run { link: Some("https://example.com".into()), ..run("label") },
            ]
        );
    }

    #[test]
    fn bold_link() {
        assert_eq!(
            runs("**TRIGGERED [#12: Alert](https://example.com/i/1)**"),
            [
                Run { bold: true, ..run("TRIGGERED ") },
                Run { bold: true, link: Some("https://example.com/i/1".into()), ..run("#12: Alert") },
            ]
        );
    }

    #[test]
    fn paragraphs_and_lists() {
        assert_eq!(to_plain("First\n\nSecond"), "First\n\nSecond");
        assert_eq!(to_plain("line one\nline two"), "line one\nline two");
        assert_eq!(to_plain("Intro\n\n- one\n- two\n\nAfter"), "Intro\n\n• one\n• two\n\nAfter");
        assert_eq!(to_plain("* a\n* b"), "• a\n• b");
        assert_eq!(to_plain("1. a\n2. b"), "1. a\n2. b");
        assert_eq!(to_plain("3. a\n4. b"), "3. a\n4. b");
        assert_eq!(to_plain("- a\n\n- b"), "• a\n• b");
        assert_eq!(to_plain("- a\n  - b\n- c"), "• a\n    • b\n• c");
    }

    #[test]
    fn text_is_not_html() {
        assert_eq!(to_plain("use Vec<String> & co"), "use Vec<String> & co");
        assert_eq!(to_plain("see https://example.com"), "see https://example.com");
        assert!(runs("see https://example.com").iter().all(|run| run.link.is_none()));
    }

    #[test]
    fn links_reduce_to_their_label() {
        assert_eq!(
            to_plain("[ada](https://x) wants to merge into [main](https://y)"),
            "ada wants to merge into main"
        );
    }
}
