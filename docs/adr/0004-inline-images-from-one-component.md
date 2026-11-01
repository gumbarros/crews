# 4. Show every picture in a message through one inline image component

- Status: accepted
- Date: 2026-10-30
- Code: `src/components/inline_image.rs`, `File::image_preview` in `src/api_types.rs`,
  `src/components/chat_message.rs`, `src/parsing.rs`

## Context

A picture reaches a message in two ways:

- Pasted into the message box, it is an `<img itemtype="http://schema.skype.com/AMSImage"
  src=".../v1/objects/<id>/views/imgo">` in the HTML, stored on Teams' media service.
- Dropped in as a file, it is uploaded to SharePoint and the message has no HTML at all, only an
  entry in the `files` property. Teams draws it from the entry's `filePreview`
  (`{previewUrl, previewWidth, previewHeight}`), a picture it made of the file and stored with the
  pasted ones, read with the same skype token (checked on a screenshot posted in a channel,
  2026-10-29).

Crews read only the first, so a dropped screenshot showed as a paperclip chip or nothing.

## Decision

- `File::image_preview()` decides whether a file shows as a picture: an image file name and a
  preview url on Teams' media service, the one host the skype token may be sent to. Files Crews
  sends carry an empty preview, so they don't qualify.
- `c_inline_image(url, size_hint)` draws any picture in a message: the cache name, the size (the
  downloaded image's, else the hint from the message), the fit to the column
  (`fit_inline_image`), the fetch once on screen and the click to expand. The HTML `<img>` and
  file previews both call it, so they can't drift apart, and a new source only has to produce a
  url and a size.
- An image file shows its picture above the file chips and keeps its chip, the only way to get the
  original: the preview is scaled down.

## Consequences

- Expanding a file preview shows the preview, not the original. Fetching the original through
  Graph on expand is left for later.
- The chat list still shows an image-only message as empty text.
