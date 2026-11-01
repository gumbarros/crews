# 2. Search messages with Teams' own search backend (Substrate)

- Status: accepted
- Date: 2026-10-30
- Code: `src/search.rs`, `src/components/search_palette.rs`, `api::substrate_search`

## Context

Crews had no message search. It holds only the latest 200 messages of a chat and the loaded
threads of a channel, so searching locally would mean crawling every conversation: hundreds of
requests, and still incomplete.

Probed with Crews' own login (2026-10-29):

- Microsoft Graph search (`POST /v1.0/search/query`, `chatMessage`) answers 403: the Teams
  client's Graph token has `ChannelMessage.Read.All` but not `Chat.Read`.
- Substrate search (`POST https://substrate.office.com/search/api/v2/query`), what the Teams web
  search box calls, works: the refresh token mints `https://substrate.office.com/search/.default`
  (`SubstrateSearch-Internal.ReadWrite`). It covers every chat and channel, answers in about
  0.5 s, pages by 25 and sorts by relevance or time.
- Its structured `filter` terms are mostly refused (HTTP 500, "Requested value … was not found"),
  but KQL in the query string works: free text with prefix matching, `from:<address>`,
  `received>=` / `received<`, `hasattachment:true`, and `ClientThreadId:"19:…"` for one chat or
  channel.
- A hit's `ClientConversationId` ends in `;messageid=<id>`: the chat message itself, or the first
  post of a channel thread. These match the ids chatsvc returns, so a hit can be found in the
  conversation once it's loaded.

## Decision

- Search through Substrate, with the request shaped like Teams web's (`powerbar` scenario, a
  random `cvid` and `logicalId`). Every filter goes in the KQL query string (`search::to_kql`).
- Cmd+F opens a palette like Cmd+K, starting with an `in:` chip for the open conversation;
  Cmd+Shift+F starts without one. Backspace in the empty input removes the last chip. Typing
  `in:` or `from:` lists chats, channels or people from the local cache to turn into a chip; an
  `in:` or `from:` that matches none is searched as typed. Slack's `after:`, `before:`, `on:` and
  `has:file` are translated to KQL.
- Ask Teams as little as possible:
  - nothing until something is typed: a chip alone asks nothing, then one letter is enough within
    a chip and two without one;
  - one request once typing stops for 300 ms; a newer query drops the answer of an older one and
    cancels its request, and closing the palette cancels both;
  - the last 20 answers are kept for 2 minutes across openings of the palette, so removing a chip
    or a letter, or searching again, asks nothing;
  - the next page of 25 only when the list is scrolled or arrowed near its end, 200 hits at most;
  - a 429 or 503 is not retried in a loop: nothing is sent for the `Retry-After` (10 s when
    missing, 2 minutes at most), then the current query is asked once more.
- Opening a hit navigates like the chat list does, tints the hit's message, and scrolls it a third
  down the conversation once its messages are on screen. iced can't scroll to a widget, so a widget
  operation measures the message inside its scrollable (`search::scroll_to_hit`). A channel hit
  also expands its thread, since the match may be in a reply.
- A hit from a chat or channel Crews doesn't list opens in Teams instead, marked "↗ Teams" in the
  list: the link Teams' own "Copy link" makes (`search::teams_link`), opened in the desktop app
  through `msteams:`. A channel link carries `groupId` and `tenantId` only when Crews knows the
  team; search gives the team as its thread id (`SkypeGroupId`), not its group.

## Consequences

Search covers every conversation for one request per pause in typing, fewer than Teams web makes.
Substrate is internal and undocumented, like the chatsvc and csa endpoints Crews already uses: if
Microsoft changes it, search shows an error and the rest of Crews is unaffected.

## Still to do

- **Older hits**: a chat hit older than the latest 200 messages opens the chat without reaching the
  message. chatsvc pages back through `_metadata.backwardLink` (a `syncState` cursor, newest
  first); `startTime` is only a lower bound and can't load messages around one. Paging back until
  the message is found should stop after a few pages and offer "Open in Teams".
- **More modifiers**: no KQL was found yet for `has:link`, `has:image` or `mentions:me`; `is:`
  filters (unread, saved, thread) can't be answered by Substrate.
