use scraper::{Html, Selector};

use crate::api;

// What a message is. Teams sends user messages, cards and system events (calls, recordings,
// roster changes) through the same stream, told apart only by messagetype, so everything that
// decides how to show a message asks this instead of matching messagetype strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageKind {
    Html,
    Text,
    Card,
    Call(CallEvent),
    // A finished meeting recording, with the link to play it
    Recording { title: Option<String>, url: String },
    Transcript,
    // Roster, topic and policy changes, typing, and recordings still being processed
    Hidden,
    // A messagetype this client doesn't know yet, never shown with its raw content
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallEvent {
    pub state: CallState,
    // Scheduled meetings carry their details, ad hoc calls don't
    pub is_meeting: bool,
    pub duration_seconds: Option<u64>,
    pub participants: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallState {
    Started,
    Ended,
    Missed,
}

impl MessageKind {
    pub fn of(message: &api::Message) -> MessageKind {
        let content = message.content.as_deref().unwrap_or("");
        match message.message_type.as_deref() {
            Some("RichText/Html") => MessageKind::Html,
            Some("Text") => MessageKind::Text,
            Some("RichText/Media_Card") => MessageKind::Card,
            Some("Event/Call") => MessageKind::Call(parse_call(content)),
            Some("RichText/Media_CallRecording") => parse_recording(content),
            Some("RichText/Media_CallTranscript") => MessageKind::Transcript,
            Some(message_type)
                if message_type.starts_with("ThreadActivity/")
                    || message_type.starts_with("Control/") =>
            {
                MessageKind::Hidden
            }
            Some(message_type) => MessageKind::Unknown(message_type.to_string()),
            None => MessageKind::Hidden,
        }
    }

    // Written by a person, so it gets a sender header and can be grouped, replied to and notified
    pub fn is_user_message(&self) -> bool {
        matches!(self, MessageKind::Html | MessageKind::Text | MessageKind::Card)
    }

    // A one line summary of a system event, None for user messages and hidden ones
    pub fn summary(&self) -> Option<String> {
        match self {
            MessageKind::Call(call) => Some(call.summary()),
            MessageKind::Recording { title, .. } => Some(match title {
                Some(title) => format!("Recording of {title} is ready"),
                None => "Recording is ready".to_string(),
            }),
            MessageKind::Transcript => Some("Transcript is ready".to_string()),
            MessageKind::Unknown(message_type) => Some(format!("Unsupported message ({message_type})")),
            _ => None,
        }
    }
}

impl CallEvent {
    fn summary(&self) -> String {
        let what = if self.is_meeting { "Meeting" } else { "Call" };
        let mut summary = match self.state {
            CallState::Started => format!("{what} started"),
            CallState::Ended => format!("{what} ended"),
            CallState::Missed => format!("Missed {}", what.to_lowercase()),
        };
        if self.state == CallState::Ended {
            if let Some(seconds) = self.duration_seconds {
                summary.push_str(&format!(" · {}", format_duration(seconds)));
            }
            match self.participants {
                0 => {}
                1 => summary.push_str(" · 1 participant"),
                count => summary.push_str(&format!(" · {count} participants")),
            }
        }
        summary
    }
}

fn format_duration(seconds: u64) -> String {
    let (hours, minutes) = (seconds / 3600, seconds % 3600 / 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m"),
        (_, 0) => format!("{hours}h"),
        _ => format!("{hours}h {minutes}m"),
    }
}

// <ended/><partlist count="17"><part><displayName>…</displayName><duration>3768</duration></part>…
// </partlist><meetingDetails>…</meetingDetails><callEventType>callEnded</callEventType>…
fn parse_call(content: &str) -> CallEvent {
    let document = Html::parse_fragment(content);
    let select = |selector: &str| Selector::parse(selector).unwrap();

    let partlist_type = document
        .select(&select("partlist"))
        .next()
        .and_then(|partlist| partlist.value().attr("type"))
        .unwrap_or("");
    let event_type = document
        .select(&select("calleventtype"))
        .next()
        .map(|element| element.text().collect::<String>())
        .unwrap_or_default();

    let state = if partlist_type == "missed" {
        CallState::Missed
    } else if event_type == "callStarted" || partlist_type == "started" {
        CallState::Started
    } else {
        CallState::Ended
    };

    let duration_seconds = document
        .select(&select("part duration"))
        .filter_map(|duration| duration.text().collect::<String>().trim().parse::<u64>().ok())
        .max();

    CallEvent {
        state,
        is_meeting: document.select(&select("meetingdetails")).next().is_some(),
        duration_seconds,
        participants: document.select(&select("part")).count(),
    }
}

// Teams posts one message when recording starts, one per chunk and one when it's ready to play,
// only the last one is worth showing.
fn parse_recording(content: &str) -> MessageKind {
    let document = Html::parse_fragment(content);
    let select = |selector: &str| Selector::parse(selector).unwrap();

    let status = document
        .select(&select("recordingstatus"))
        .next()
        .and_then(|element| element.value().attr("status"))
        .unwrap_or("");
    let url = document
        .select(&select("a"))
        .next()
        .and_then(|element| element.value().attr("href"))
        .filter(|url| !url.is_empty());

    match url {
        Some(url) if status == "Success" => MessageKind::Recording {
            title: document
                .select(&select("title"))
                .next()
                .map(|element| element.text().collect::<String>().trim().to_string())
                .filter(|title| !title.is_empty()),
            url: url.to_string(),
        },
        _ => MessageKind::Hidden,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(message_type: &str, content: &str) -> api::Message {
        serde_json::from_value(serde_json::json!({
            "messagetype": message_type,
            "from": null,
            "content": content,
        }))
        .unwrap()
    }

    const CALL_ENDED: &str = r#"<ended/><partlist alt="" count="2"><part identity="8:orgid:a"><name>8:orgid:a</name><displayName>Ana</displayName><duration>3768</duration></part><part identity="8:orgid:b"><name>8:orgid:b</name><displayName>Daniel O&apos;Brien</displayName><duration>3768</duration></part></partlist><meetingDetails><meetingDetails><organizerUpn>ana@example.com</organizerUpn><meetingType>Recurring</meetingType><instanceDetails><subject>Engineering Team</subject><type>Occurrence</type></instanceDetails></meetingDetails></meetingDetails><callEventType>callEnded</callEventType>
<conversationStartTime>01/15/2026 09:00:00</conversationStartTime>
<conversationUrl>https://api.flightproxy.teams.microsoft.com/conv/x?i=1&amp;e=2</conversationUrl>
<callId>7bddce7c-b3ec-4ed1-b66c-830ed65f6a0a</callId>
<wasGcpBotInvited>False</wasGcpBotInvited>"#;

    const CALL_STARTED: &str = r#"<partlist alt =""></partlist><meetingDetails><meetingDetails><organizerUpn>ana@example.com</organizerUpn><instanceDetails><subject>Weekly sync</subject></instanceDetails></meetingDetails></meetingDetails><callEventType>callStarted</callEventType>
<callId>de35ff9b-3027-4d1b-860e-009c06f8b7c8</callId>"#;

    #[test]
    fn meeting_ended_shows_duration_and_participants() {
        let kind = MessageKind::of(&message("Event/Call", CALL_ENDED));
        assert_eq!(
            kind,
            MessageKind::Call(CallEvent {
                state: CallState::Ended,
                is_meeting: true,
                duration_seconds: Some(3768),
                participants: 2,
            })
        );
        assert_eq!(kind.summary().unwrap(), "Meeting ended · 1h 2m · 2 participants");
        assert!(!kind.is_user_message());
    }

    #[test]
    fn meeting_started() {
        let kind = MessageKind::of(&message("Event/Call", CALL_STARTED));
        assert_eq!(kind.summary().unwrap(), "Meeting started");
    }

    #[test]
    fn ad_hoc_and_missed_calls() {
        let ended = r#"<ended/><partlist type="ended" alt=""><part identity="8:orgid:a"><duration>42</duration></part></partlist>"#;
        assert_eq!(
            MessageKind::of(&message("Event/Call", ended)).summary().unwrap(),
            "Call ended · 42s · 1 participant"
        );

        let missed = r#"<partlist type="missed" alt=""><part identity="8:orgid:a"></part></partlist>"#;
        assert_eq!(MessageKind::of(&message("Event/Call", missed)).summary().unwrap(), "Missed call");
    }

    #[test]
    fn only_finished_recordings_are_shown() {
        let ready = r#"<URIObject format_version="1.1" type="Video.2/CallRecording.1" uri="" version="1.0"><RecordingStatus status="Success" code="200" shortChunk="False"><amsErrorResult /></RecordingStatus><Title>Engineering Team</Title><a href="https://example.sharepoint.com/recording">Play</a><OriginalName v="Engineering Team-Meeting Recording.mp4" /></URIObject>"#;
        assert_eq!(
            MessageKind::of(&message("RichText/Media_CallRecording", ready)),
            MessageKind::Recording {
                title: Some("Engineering Team".to_string()),
                url: "https://example.sharepoint.com/recording".to_string(),
            }
        );

        let chunk = r#"<URIObject type="Video.2/CallRecording.1"><RecordingStatus status="ChunkFinished" code="202"></RecordingStatus><Title>Engineering Team</Title><a href="">Play</a></URIObject>"#;
        assert_eq!(MessageKind::of(&message("RichText/Media_CallRecording", chunk)), MessageKind::Hidden);
    }

    #[test]
    fn transcript_never_shows_its_json() {
        let content = r#"{\"scopeId\":\"69de68a8\",\"callId\":\"69de68a8\",\"isDeleted\":false}"#;
        let kind = MessageKind::of(&message("RichText/Media_CallTranscript", content));
        assert_eq!(kind.summary().unwrap(), "Transcript is ready");
    }

    #[test]
    fn roster_changes_are_hidden() {
        for message_type in [
            "ThreadActivity/AddMember",
            "ThreadActivity/DeleteMember",
            "ThreadActivity/TopicUpdate",
            "ThreadActivity/MemberJoined",
            "ThreadActivity/MeetingPolicyUpdated",
            "Control/Typing",
        ] {
            assert_eq!(MessageKind::of(&message(message_type, "<x/>")), MessageKind::Hidden, "{message_type}");
        }
    }

    #[test]
    fn unknown_types_are_named_not_dumped() {
        let kind = MessageKind::of(&message("Event/SomethingNew", "<raw>payload</raw>"));
        assert_eq!(kind.summary().unwrap(), "Unsupported message (Event/SomethingNew)");
    }

    #[test]
    fn user_messages() {
        for message_type in ["RichText/Html", "Text", "RichText/Media_Card"] {
            assert!(MessageKind::of(&message(message_type, "hi")).is_user_message(), "{message_type}");
        }
    }
}
