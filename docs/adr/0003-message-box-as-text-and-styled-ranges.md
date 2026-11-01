# 3. Keep the message box as text plus styled ranges

- Status: accepted
- Date: 2026-10-30
- Code: `src/draft.rs`, `src/completion.rs`, `src/components/message_area.rs`, `Draft*` in `src/main.rs`

## Context

The message box is iced's `text_editor`, which holds plain text with one style. Mentions, styles
without visible markers, emoji completion and code all need the box to know more than its text.
Three ways were weighed:

- Markdown in the text, styled by the editor's highlighter: cheapest, but the markers stay visible.
- Plain text plus a list of styled ranges kept next to it, drawn by the highlighter.
- A rich text editor of our own: full fidelity, but cursor, selection, IME, clipboard and wrapping
  rewritten, which is where editors break.

The highlighter can only set the color and font of a range: no background, underline or
strikethrough, and nothing can be hidden. The caret's pixel position isn't exposed either.

What Teams web sends was taken from 1,328 messages read back from chats and channels and from one
reply captured in Teams web (2026-10-29):

- A person mention is one `<span itemscope="" itemtype="http://schema.skype.com/Mention"
  itemid="N">` per word of the name, joined by `&nbsp;`, and a `mentions` property, a JSON string of
  `{itemid (number), mri, mentionType, displayName}`. A shared contact card is a mention too, with
  `mentionType` `share-contact`.
- A code block is `<pre class="language-plaintext" itemid="codeBlockEditor-<uuid>"><code>`, lines
  joined by `<br>`, indentation as `&nbsp;`.
- A link is `<a href itemtype="http://schema.skype.com/HyperLink" rel title target itemid>`.
- A reply is a `blockquote` of type `Reply` with the quoted message's id, its sender's id in the
  `strong`, and a preview, plus a `qtdMsgs` property, a JSON string of `{messageId (string), sender,
  time (number)}`. Without `qtdMsgs`, or with the sender wrong, Teams shows the quote as "isn't
  verified".

## Decision

- A draft is its text plus styled byte ranges (`Draft`, `Span`). The editor's `Content` is only
  readable from outside; every edit goes through `Draft::perform`, which applies it and moves the
  ranges with the text, so they can't drift. Rules: text typed at the end of bold, italic,
  underline, strikethrough or a code block continues the style, not at its start; code and links
  don't grow; an edit inside a mention turns it back into plain text; a code block covers whole
  lines. A seeded random-edit test checks these after every step.
- Typed markdown turns into styles as its closing marker is typed (`*x*`, `_x_`, `**x**`, `~~x~~`,
  `` `x` ``, a line of ```` ``` ```` then Shift+Enter); Backspace right after, or ⌘Z, gives the
  markers back. Web addresses with `http(s)://` or `www.` become links once finished, `www.` ones
  with `https://` in front; bare names like `draft.rs` don't, since file names end in real country
  domains.
- `@` and `:` complete from one list above the box, filled once typing pauses for 150 ms. Mentions
  come from a group chat's members, or in a channel from the directory without outside guests.
- Undo and redo keep whole drafts, a word, a run of deletions or a conversion at a time.
- Sending builds the HTML Teams web sends. Markdown typed in the text still applies: spans go
  through it as ASCII separator placeholders (U+001C–U+001F), which markdown leaves alone and at
  which a linked URL ends.
- A reply is a chip above the box, kept with the draft's attachments, never in the text.
- The highlighter gives code its own colors, since it can't draw a background behind it.

## Consequences

Styles, mentions, emoji, code, links, undo and replies work without leaving iced's editor, which
keeps cursor, selection, IME and wrapping. What it can't show stays a limit of the box: no
background behind code, no underline or strikethrough there (both are sent), and lists still
typed as `- `. Widgets around the editor must keep the tree's shape and decide keys in `update()`
(see "iced widget state" in CLAUDE.md), or the editor loses focus or acts on a stale view.

## Future work

Left out for now, roughly in order of value:

- Mention suggestions in a channel from the team's members, fetched once per team and cached. The
  directory can suggest someone outside the team, whom Teams won't notify.
- Keep drafts across restarts. A `DraftText` already holds everything a draft needs.
- Forward a message to another chat: the whole original in a `Forward` blockquote with
  `originalMessageContext`, after capturing one forward from Teams web. Images belong to the
  original chat's storage and need a decision.
- Lists and quotes as line styles instead of typed `- ` and `> `.
- Show underline in the box, with a color like code has.
- Remember the Aa formatting choice.
- Convert pasted fenced code into a code block.
- Spell check. iced doesn't use the system's, and the box can't draw squiggles, so it needs a fork
  of iced's `text_editor`. Worth a short spike to size it first.
