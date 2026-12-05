# 6. A demo mode with a made-up organization

- Status: accepted
- Date: 2026-12-05
- Code: `src/demo/`, `demo/`, `scripts/shoot-readme.sh`, `scripts/frame-readme.py`

## Context

The README needs screenshots, and screenshots of a real tenant can't be published: names,
messages and pictures belong to colleagues, and blurring them looks cheap. They also go stale
with every UI change unless they are cheap to take again.

## Decision

- A `demo` cargo feature compiles `src/demo/api.rs` in place of `src/api.rs`
  (`#[cfg_attr(feature = "demo", path = "demo/api.rs")] mod api`). It re-exports the real module
  and shadows every function that reaches a Microsoft service. The rest of the app is unchanged,
  so the demo shows the real views; the seams are four `cfg`s in `main.rs` (the module, a
  `Message::Demo` variant, presences and no websocket) and the folder name in `utils.rs`.
- The organization is data, `demo/org.json`: people, chats, channels, a meeting, with times in
  minutes before launch. `fixtures.rs` expands it into the JSON the services send and parses that
  with the real types, so the deserializers run too. Mentions (`@{id}`), inline images, replies,
  cards and the activity feed are derived from it.
- The demo uses its own cache and settings folders (`local.crews-demo`) and empties them at every
  start: it can't read or overwrite a real account's tokens, chats or settings, and every run
  starts from the same state.
- With `CREWS_SHOOT=<folder>` the demo walks through scenes, each a list of the messages clicks and
  shortcuts send, and saves the window with iced's `window::screenshot`. Framing (window buttons,
  shadow, hero layout, themes mosaic) is HTML rendered by headless Chrome, outside the app.
- Pictures are drawn by `demo/make_images.py`, so everything published is ours.

## Consequences

`scripts/shoot-readme.sh` rebuilds every README image in about a minute. A new view gets a shot by
adding a scene. The demo also serves for working on the UI without an account.

An action that would change something on the server succeeds locally (sending, reacting) or says it
isn't available in the demo (uploads, search, new chats). A new network function in `api.rs` must
get a shadow in `src/demo/api.rs`, or the demo would call the real service with a fake token.

## Still to do

- **Search** has no demo results; `substrate_search` could match the fixtures' messages.
- **Hover** depends on where the mouse is while shooting; the script asks to keep it away.
