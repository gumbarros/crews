# 1. Render Teams cards natively

- Status: accepted
- Date: 2026-10-29
- Code: `src/cards/`

## Context

Bot and connector posts (GitHub, PagerDuty, Jira, Workflows, Approvals…) arrive as
`RichText/Media_Card` messages whose content is `<URIObject><Swift b64="…"/></URIObject>`. The
base64 decodes to a Bot Framework activity holding Adaptive Cards, or older hero, thumbnail and
O365 connector cards. Crews printed the decoded JSON as text.

## Decision

- Parse, model and render separately: `envelope.rs` decodes the activity, `adaptive.rs` holds a
  typed Adaptive Card model, `legacy.rs` converts hero/thumbnail/O365 cards into that same model,
  and `render.rs` is the one renderer. `host_style.rs` is the single place for the look.
- Parse leniently. Elements are parsed one at a time; an unknown or malformed one honours its
  `fallback` (another element, or `"drop"`) without breaking its siblings. Enum values are
  case-insensitive, unknown values fall back to the default, and `version` is ignored.
- Never show raw JSON. A card with nothing drawable shows its text: `summary`, then
  `fallbackText`, then the card's own text, then "Card". Copy Text and Reply use the same text.
- `targetWidth` picks elements from the card's actual width (`responsive`).
- Images are loaded only through the Teams proxy, with the skype token, so other hosts never learn
  who read a card. They're cached without the signed `token` of the link they proxy: links such
  as GitHub Enterprise avatars expire within about an hour, and one fresh card fills in the
  avatar for the same person's older cards. When every link has expired, a person's initials show.
- Parsed cards are memoized by content hash, because the view runs every frame.

## Consequences

Cards render close to Teams, and new element or card types touch one place. Teams itself can't
show expired avatars on old cards either; Crews shows initials there instead of a blank.

## Still to do

- **Submit / Execute actions** ("Comment", "Acknowledge", "Approve") are hidden. They need a bot
  invoke round-trip (and `task/fetch` dialogs); the model keeps them, so wiring them up is local
  to `render.rs` plus an API call.
- **Action.ShowCard** ("Add Note", "Create Meeting") shows as a disabled button. Expanding the
  nested card inline needs expanded state on the app, e.g. a `HashSet<(message_id, action_index)>`.
- **Action.ToggleVisibility** (PagerDuty's "Show description") renders but can't be clicked. It
  needs per-message toggled element ids in app state.
- **maxLines** cuts the text at that many lines but adds no "…".
- **`wrap: false`** is ignored: text always wraps, because some bots leave `wrap` unset and their
  text would otherwise be cut to one line.
- **Images from other hosts** (not proxied by Teams) aren't loaded; their `altText` shows instead.
- **Failed image downloads** aren't retried until the app restarts.
- **Inputs** (`Input.Text`, `Input.ChoiceSet`, …) aren't rendered; they only matter once Submit works.
- **The shared image placeholder** (`c_cached_image`) builds its viewport trigger the same way
  as the card one that was laid out at 0×0 inside `responsive`. Other images load fine, so it was
  left alone; check it first if an image ever stays gray.
