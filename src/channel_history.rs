// Older threads of a channel, loaded 20 at a time when I scroll to the top, like Teams does.
// The channel endpoint pages by a continuation token, newest activity first. One request per
// scroll into the top zone, never while one is in flight, never once the channel has no more,
// and after a failure only on a new scroll at least FAILED_WAIT later.
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::api::TeamConversations;

// How close to the top the view has to come to load the page before
pub const NEAR_TOP: f32 = 200.0;
const FAILED_WAIT: Duration = Duration::from_secs(10);

// A refreshed first page goes on top, the threads loaded before stay under it. Once older pages
// are loaded their cursor is kept, the fresh one would load the second page again.
pub fn merge_first_page(
    existing: Option<TeamConversations>,
    fresh: TeamConversations,
) -> TeamConversations {
    let Some(existing) = existing else {
        return fresh;
    };

    let (continuation_token, has_more) = if existing.older_loaded {
        (existing.continuation_token, existing.has_more)
    } else {
        (fresh.continuation_token, fresh.has_more)
    };

    let mut reply_chains = fresh.reply_chains;
    let fresh_ids: HashSet<String> = reply_chains.iter().map(|chain| chain.id.clone()).collect();
    reply_chains.extend(
        existing
            .reply_chains
            .into_iter()
            .filter(|chain| !fresh_ids.contains(&chain.id)),
    );

    TeamConversations {
        reply_chains,
        continuation_token,
        has_more,
        older_loaded: existing.older_loaded,
    }
}

// An older page goes under what is there, without threads that moved up since
pub fn append_older(existing: TeamConversations, older: TeamConversations) -> TeamConversations {
    let mut reply_chains = existing.reply_chains;
    let ids: HashSet<String> = reply_chains.iter().map(|chain| chain.id.clone()).collect();
    reply_chains.extend(
        older
            .reply_chains
            .into_iter()
            .filter(|chain| !ids.contains(&chain.id)),
    );

    TeamConversations {
        reply_chains,
        continuation_token: older.continuation_token,
        has_more: older.has_more,
        older_loaded: true,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum OlderFailed {
    Request,
    LoginExpired,
}

#[derive(Debug, Default)]
pub struct OlderPages {
    loading: HashSet<String>, // Channel ids with a request in flight
    failed_at: HashMap<String, Instant>, // Channel id to when its last request failed
    near_top: Option<String>, // The channel whose view was last near the top
}

impl OlderPages {
    pub fn is_loading(&self, channel_id: &str) -> bool {
        self.loading.contains(channel_id)
    }

    // Called on every scroll of a channel. True only when the view just came near the top and
    // there is a page before to load.
    pub fn should_load(
        &mut self,
        channel_id: &str,
        conversations: Option<&TeamConversations>,
        distance_from_top: f32,
        now: Instant,
    ) -> bool {
        let is_near_top = distance_from_top < NEAR_TOP;
        let was_near_top = self.near_top.as_deref() == Some(channel_id);
        self.near_top = is_near_top.then(|| channel_id.to_string());

        if !is_near_top || was_near_top || self.loading.contains(channel_id) {
            return false;
        }
        if self
            .failed_at
            .get(channel_id)
            .is_some_and(|at| now.duration_since(*at) < FAILED_WAIT)
        {
            return false;
        }
        let Some(conversations) = conversations else {
            return false;
        };
        conversations.has_more != Some(false)
            && conversations
                .continuation_token
                .as_ref()
                .is_some_and(|token| !token.is_empty())
    }

    pub fn started(&mut self, channel_id: &str) {
        self.loading.insert(channel_id.to_string());
    }

    pub fn finished(&mut self, channel_id: &str, failed_at: Option<Instant>) {
        self.loading.remove(channel_id);
        match failed_at {
            Some(at) => self.failed_at.insert(channel_id.to_string(), at),
            None => self.failed_at.remove(channel_id),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Conversation;

    fn chain(id: &str) -> Conversation {
        Conversation {
            messages: vec![],
            container_id: "19:channel@thread.tacv2".to_string(),
            id: id.to_string(),
            latest_delivery_time: String::new(),
        }
    }

    fn page(ids: &[&str], token: Option<&str>, has_more: Option<bool>) -> TeamConversations {
        TeamConversations {
            reply_chains: ids.iter().map(|id| chain(id)).collect(),
            continuation_token: token.map(str::to_string),
            has_more,
            older_loaded: false,
        }
    }

    fn ids(conversations: &TeamConversations) -> Vec<&str> {
        conversations.reply_chains.iter().map(|chain| chain.id.as_str()).collect()
    }

    #[test]
    fn parses_the_paging_fields_and_payloads_without_them() {
        let paged: TeamConversations = serde_json::from_str(
            r#"{"replyChains": [], "continuationToken": "abc", "hasMore": true}"#,
        )
        .unwrap();
        assert_eq!(paged.continuation_token.as_deref(), Some("abc"));
        assert_eq!(paged.has_more, Some(true));
        assert!(!paged.older_loaded);

        let old: TeamConversations = serde_json::from_str(r#"{"replyChains": []}"#).unwrap();
        assert_eq!(old.continuation_token, None);
        assert_eq!(old.has_more, None);
    }

    #[test]
    fn first_page_without_anything_loaded_is_taken_as_is() {
        let merged = merge_first_page(None, page(&["a", "b"], Some("t1"), Some(true)));
        assert_eq!(ids(&merged), ["a", "b"]);
        assert_eq!(merged.continuation_token.as_deref(), Some("t1"));
    }

    #[test]
    fn refreshed_first_page_moves_active_threads_up_without_duplicates() {
        let existing = page(&["a", "b", "c"], Some("t1"), Some(true));
        let merged = merge_first_page(Some(existing), page(&["c", "a"], Some("t2"), Some(true)));
        assert_eq!(ids(&merged), ["c", "a", "b"]);
        // Nothing older was loaded, so the fresh cursor is the right one
        assert_eq!(merged.continuation_token.as_deref(), Some("t2"));
    }

    #[test]
    fn refreshed_first_page_keeps_loaded_history_and_its_cursor() {
        let first = page(&["a", "b"], Some("t1"), Some(true));
        let loaded = append_older(first, page(&["c", "d"], Some("t2"), Some(false)));
        let merged = merge_first_page(Some(loaded), page(&["e", "a"], Some("fresh"), Some(true)));
        assert_eq!(ids(&merged), ["e", "a", "b", "c", "d"]);
        assert_eq!(merged.continuation_token.as_deref(), Some("t2"));
        assert_eq!(merged.has_more, Some(false));
        assert!(merged.older_loaded);
    }

    #[test]
    fn older_page_goes_under_without_threads_already_there() {
        let existing = page(&["a", "b"], Some("t1"), Some(true));
        let appended = append_older(existing, page(&["b", "c"], Some("t2"), Some(true)));
        assert_eq!(ids(&appended), ["a", "b", "c"]);
        assert_eq!(appended.continuation_token.as_deref(), Some("t2"));
        assert!(appended.older_loaded);
    }

    #[test]
    fn older_page_takes_the_last_cursor() {
        let existing = page(&["a"], Some("t1"), Some(true));
        let appended = append_older(existing, page(&["b"], None, Some(false)));
        assert_eq!(appended.continuation_token, None);
        assert_eq!(appended.has_more, Some(false));
    }

    #[test]
    fn loads_when_the_view_comes_near_the_top() {
        let conversations = page(&["a"], Some("t1"), Some(true));
        let now = Instant::now();
        let mut older = OlderPages::default();
        assert!(!older.should_load("ch", Some(&conversations), 900.0, now));
        assert!(older.should_load("ch", Some(&conversations), 100.0, now));
    }

    #[test]
    fn opening_a_channel_at_the_top_counts_as_coming_near_it() {
        let conversations = page(&["a"], Some("t1"), Some(true));
        let mut older = OlderPages::default();
        assert!(older.should_load("ch", Some(&conversations), 0.0, Instant::now()));
    }

    #[test]
    fn staying_near_the_top_loads_only_once() {
        let conversations = page(&["a"], Some("t1"), Some(true));
        let now = Instant::now();
        let mut older = OlderPages::default();
        assert!(older.should_load("ch", Some(&conversations), 100.0, now));
        assert!(!older.should_load("ch", Some(&conversations), 50.0, now));
        assert!(!older.should_load("ch", Some(&conversations), 0.0, now));
        // Leaving the top zone and coming back is a new scroll to the top
        assert!(!older.should_load("ch", Some(&conversations), 600.0, now));
        assert!(older.should_load("ch", Some(&conversations), 0.0, now));
    }

    #[test]
    fn another_channel_near_the_top_is_its_own_transition() {
        let conversations = page(&["a"], Some("t1"), Some(true));
        let now = Instant::now();
        let mut older = OlderPages::default();
        assert!(older.should_load("one", Some(&conversations), 0.0, now));
        assert!(older.should_load("two", Some(&conversations), 0.0, now));
    }

    #[test]
    fn never_while_a_request_is_in_flight() {
        let conversations = page(&["a"], Some("t1"), Some(true));
        let now = Instant::now();
        let mut older = OlderPages::default();
        older.started("ch");
        assert!(older.is_loading("ch"));
        assert!(!older.should_load("ch", Some(&conversations), 0.0, now));
        older.finished("ch", None);
        older.should_load("ch", Some(&conversations), 600.0, now);
        assert!(older.should_load("ch", Some(&conversations), 0.0, now));
    }

    #[test]
    fn never_when_the_channel_has_no_more() {
        let now = Instant::now();
        let mut older = OlderPages::default();
        let done = page(&["a"], Some("t1"), Some(false));
        assert!(!older.should_load("ch", Some(&done), 0.0, now));
        older.should_load("ch", None, 600.0, now);
        let no_token = page(&["a"], None, Some(true));
        assert!(!older.should_load("ch", Some(&no_token), 0.0, now));
        older.should_load("ch", None, 600.0, now);
        let empty_token = page(&["a"], Some(""), None);
        assert!(!older.should_load("ch", Some(&empty_token), 0.0, now));
        older.should_load("ch", None, 600.0, now);
        assert!(!older.should_load("ch", None, 0.0, now));
    }

    #[test]
    fn after_a_failure_waits_before_the_next_scroll_to_the_top() {
        let conversations = page(&["a"], Some("t1"), Some(true));
        let failed = Instant::now();
        let mut older = OlderPages::default();
        older.started("ch");
        older.finished("ch", Some(failed));

        assert!(!older.should_load("ch", Some(&conversations), 0.0, failed + Duration::from_secs(3)));
        older.should_load("ch", Some(&conversations), 600.0, failed + Duration::from_secs(5));
        assert!(!older.should_load("ch", Some(&conversations), 0.0, failed + Duration::from_secs(9)));
        older.should_load("ch", Some(&conversations), 600.0, failed + Duration::from_secs(10));
        assert!(older.should_load("ch", Some(&conversations), 0.0, failed + Duration::from_secs(11)));
    }
}
