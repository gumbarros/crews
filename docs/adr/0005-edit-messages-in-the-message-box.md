# 5. Edit and delete my messages in the message box

- Status: accepted
- Date: 2026-10-30
- Code: `src/message_edit.rs`, `edit_message` in `src/api.rs`, `start_edit` / `save_edit` in
  `src/main.rs`, `c_editing` in `src/components/message_area.rs`

## Context

Crews is keyboard first: Arrow Up in an empty message box should open my last message to edit
it, and emptying the box should delete it, so one gesture covers both.

What Teams web sends (read from Teams web, 2026-10-30, a post in a channel):

- An edit is `PUT …/users/ME/conversations/<conversation>/messages/<id>` with the whole message
  again, as it posts a new one: the original `clientmessageid`, `composetime` and
  `originalarrivaltime`, the new `content`, `version` set to the edit time and
  `properties.edittime` in ms. The conversation is the chat or the channel, a reply's too.
- Every property goes again, so whatever the edit leaves out (mentions, files, the quote's
  `qtdMsgs`) is gone from the message.
- A delete is `DELETE …/messages/<id>?behavior=softDelete`, as Crews already sent it.

The message box holds a draft as text plus styled ranges (ADR 3), built from typing. An edit
needs the reverse: the message's HTML back into a draft.

## Decision

- `message_edit::from_html` reads the HTML into the draft it could have been typed as: styles,
  inline code, code blocks, links, mentions (a name's words joined into one), lists, quotes and
  emoji. Text that would read as markdown when sent again (`2*3*4`, a line starting `1. `) is
  marked literal so it goes back out as it reads. Tests check that a typed draft, sent and read
  back, is the same draft.
- What the box can't show is kept aside and sent back unchanged around the edited text: the quote
  of a reply (with its `qtdMsgs`), images (with their `amsreferences`), and the files, which now
  keep every field Teams sent (`File::rest`).
- A message the box can't write (a table, a heading, a forwarded message, a card) isn't
  editable rather than losing part of it on save.
- Arrow Up in an empty box (no text, attachments or reply) edits my newest message written by
  hand in the open chat or channel, posts and replies alike. The menu's "Edit message" opens a
  given one. The draft in the box waits aside and comes back when the edit ends. Esc cancels.
- Saving makes one request at most: none if nothing changed, a delete if the text is empty (no
  confirmation: it can be restored from the menu), else the edit. Only loaded messages are
  looked at, nothing is fetched. The change shows at once; on failure the message goes back as it
  was, the error shows, and the edited text returns to the box. No automatic retry.

## Consequences

- Images and files can't be removed or added while editing, only the text. Emptying the text
  deletes the whole message, images and files with it.
- Link preview cards and `links` aren't kept: an edit sends them empty, as a new message does.
- Formatting Crews can't type (colours, fonts, headings) makes a message not editable here.
