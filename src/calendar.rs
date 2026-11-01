// Meeting reminders: decides which calendar events get a banner. The calendar is only ever read.
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use std::collections::HashMap;

use crate::api::{CalendarEvent, DateTimeTimeZone};

pub const MEETING_REMINDER_LEAD: Duration = Duration::minutes(15);
// How long a started meeting keeps its banner when nobody dismissed it
pub const MEETING_REMINDER_AFTER_START: Duration = Duration::minutes(10);
pub const CALENDAR_REFRESH: Duration = Duration::minutes(5);
pub const CALENDAR_LOOKAHEAD: Duration = Duration::hours(24);
const KEEP_DISMISSED: Duration = Duration::days(2);
pub const DISMISSED_CACHE_FILE: &str = "dismissed_meetings.json";

// Dismissed reminders, keyed by reminder_key, with the meeting's end time in epoch seconds so old
// entries can be dropped
pub type DismissedMeetings = HashMap<String, i64>;

// The events are requested in UTC, see api::calendar_view
pub fn parse_graph_time(time: &DateTimeTimeZone) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(&time.date_time, "%Y-%m-%dT%H:%M:%S%.f")
        .ok()
        .map(|naive| naive.and_utc())
}

pub fn graph_time_param(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

// A recurring meeting has one id per occurrence, and a moved meeting gets a new start, so both get
// their own banner
pub fn reminder_key(event: &CalendarEvent) -> String {
    format!("{}|{}", event.id, event.start.date_time)
}

pub fn join_url(event: &CalendarEvent) -> Option<&str> {
    event
        .online_meeting
        .as_ref()
        .and_then(|meeting| meeting.join_url.as_deref())
        .filter(|url| !url.is_empty())
}

pub fn location(event: &CalendarEvent) -> Option<&str> {
    event
        .location
        .as_ref()
        .and_then(|location| location.display_name.as_deref())
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

// Meetings that should show a banner right now, earliest first
pub fn due_reminders<'a>(
    events: &'a [CalendarEvent],
    dismissed: &DismissedMeetings,
    now: DateTime<Utc>,
) -> Vec<&'a CalendarEvent> {
    let mut due: Vec<(&CalendarEvent, DateTime<Utc>)> = events
        .iter()
        .filter(|event| !event.is_cancelled.unwrap_or(false) && !event.is_all_day.unwrap_or(false))
        .filter(|event| event.show_as.as_deref() != Some("free"))
        .filter(|event| {
            event
                .response_status
                .as_ref()
                .and_then(|status| status.response.as_deref())
                != Some("declined")
        })
        .filter(|event| !dismissed.contains_key(&reminder_key(event)))
        .filter_map(|event| {
            let start = parse_graph_time(&event.start)?;
            let end = parse_graph_time(&event.end)?;
            let hide_at = (start + MEETING_REMINDER_AFTER_START).min(end);
            (now >= start - MEETING_REMINDER_LEAD && now < hide_at).then_some((event, start))
        })
        .collect();
    due.sort_by_key(|(_, start)| *start);
    due.into_iter().map(|(event, _)| event).collect()
}

// Other instances write the same file, so their dismissals are merged in instead of overwritten
pub fn merge_dismissed(into: &mut DismissedMeetings, other: DismissedMeetings, now: DateTime<Utc>) {
    into.extend(other);
    let oldest = (now - KEEP_DISMISSED).timestamp();
    into.retain(|_, end| *end >= oldest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{OnlineMeetingInfo, ResponseStatus};

    fn time(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn graph_time(s: &str) -> DateTimeTimeZone {
        DateTimeTimeZone {
            date_time: s.to_string(),
            time_zone: "UTC".to_string(),
        }
    }

    fn event(id: &str, start: &str, end: &str) -> CalendarEvent {
        CalendarEvent {
            id: id.to_string(),
            subject: Some(id.to_string()),
            start: graph_time(start),
            end: graph_time(end),
            is_all_day: Some(false),
            is_cancelled: Some(false),
            show_as: Some("busy".to_string()),
            response_status: Some(ResponseStatus {
                response: Some("accepted".to_string()),
            }),
            online_meeting: None,
            location: None,
        }
    }

    fn due_ids(events: &[CalendarEvent], dismissed: &DismissedMeetings, now: &str) -> Vec<String> {
        due_reminders(events, dismissed, time(now))
            .iter()
            .map(|event| event.id.clone())
            .collect()
    }

    #[test]
    fn parses_graph_times() {
        let parsed = parse_graph_time(&graph_time("2026-10-29T09:45:00.0000000")).unwrap();
        assert_eq!(parsed, time("2026-10-29T09:45:00Z"));
        assert!(parse_graph_time(&graph_time("not a time")).is_none());
    }

    #[test]
    fn shows_from_fifteen_minutes_before_until_ten_after() {
        let events = [event("a", "2026-10-29T10:00:00.0000000", "2026-10-29T11:00:00.0000000")];
        let none = DismissedMeetings::new();
        assert!(due_ids(&events, &none, "2026-10-29T09:44:59Z").is_empty());
        assert_eq!(due_ids(&events, &none, "2026-10-29T09:45:00Z"), ["a"]);
        assert_eq!(due_ids(&events, &none, "2026-10-29T10:09:59Z"), ["a"]);
        assert!(due_ids(&events, &none, "2026-10-29T10:10:00Z").is_empty());
    }

    #[test]
    fn short_meeting_hides_when_it_ends() {
        let events = [event("a", "2026-10-29T10:00:00.0000000", "2026-10-29T10:05:00.0000000")];
        let none = DismissedMeetings::new();
        assert_eq!(due_ids(&events, &none, "2026-10-29T10:04:00Z"), ["a"]);
        assert!(due_ids(&events, &none, "2026-10-29T10:05:00Z").is_empty());
    }

    #[test]
    fn skips_cancelled_all_day_free_declined_and_dismissed() {
        let start = "2026-10-29T10:00:00.0000000";
        let end = "2026-10-29T11:00:00.0000000";
        let mut cancelled = event("cancelled", start, end);
        cancelled.is_cancelled = Some(true);
        let mut all_day = event("all_day", start, end);
        all_day.is_all_day = Some(true);
        let mut free = event("free", start, end);
        free.show_as = Some("free".to_string());
        let mut declined = event("declined", start, end);
        declined.response_status = Some(ResponseStatus {
            response: Some("declined".to_string()),
        });
        let mut tentative = event("tentative", start, end);
        tentative.show_as = Some("tentative".to_string());
        let dismissed_event = event("dismissed", start, end);
        let dismissed = DismissedMeetings::from([(reminder_key(&dismissed_event), 0)]);

        let events = [cancelled, all_day, free, declined, dismissed_event, tentative];
        assert_eq!(due_ids(&events, &dismissed, "2026-10-29T09:50:00Z"), ["tentative"]);
    }

    #[test]
    fn earliest_meeting_comes_first() {
        let events = [
            event("later", "2026-10-29T10:05:00.0000000", "2026-10-29T11:00:00.0000000"),
            event("sooner", "2026-10-29T10:00:00.0000000", "2026-10-29T10:30:00.0000000"),
        ];
        assert_eq!(
            due_ids(&events, &DismissedMeetings::new(), "2026-10-29T09:55:00Z"),
            ["sooner", "later"]
        );
    }

    #[test]
    fn moved_meeting_reminds_again() {
        let original = event("a", "2026-10-29T10:00:00.0000000", "2026-10-29T11:00:00.0000000");
        let dismissed = DismissedMeetings::from([(reminder_key(&original), 0)]);
        let moved = [event("a", "2026-10-29T10:30:00.0000000", "2026-10-29T11:30:00.0000000")];
        assert_eq!(due_ids(&moved, &dismissed, "2026-10-29T10:20:00Z"), ["a"]);
    }

    #[test]
    fn join_url_ignores_missing_and_empty_links() {
        let mut online = event("a", "2026-10-29T10:00:00.0000000", "2026-10-29T11:00:00.0000000");
        assert_eq!(join_url(&online), None);
        online.online_meeting = Some(OnlineMeetingInfo {
            join_url: Some(String::new()),
        });
        assert_eq!(join_url(&online), None);
        online.online_meeting = Some(OnlineMeetingInfo {
            join_url: Some("https://teams.microsoft.com/l/meetup-join/x".to_string()),
        });
        assert_eq!(join_url(&online), Some("https://teams.microsoft.com/l/meetup-join/x"));
    }

    #[test]
    fn merging_dismissed_keeps_both_and_drops_old() {
        let now = time("2026-10-29T10:00:00Z");
        let mut mine = DismissedMeetings::from([("mine".to_string(), now.timestamp())]);
        let theirs = DismissedMeetings::from([
            ("theirs".to_string(), now.timestamp()),
            ("old".to_string(), (now - Duration::days(3)).timestamp()),
        ]);
        merge_dismissed(&mut mine, theirs, now);
        let mut keys: Vec<_> = mine.keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, ["mine", "theirs"]);
    }
}
