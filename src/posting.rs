// Where I can't write, from the settings the teams and chats list already brings, so the message
// box is left out there instead of sending something Teams refuses. Crews only starts new posts
// in channels (a reply quotes into a new post), so a channel that takes only replies is closed too.
// Where I can, the message box's placeholder names the chat or channel the message goes to.
use std::collections::HashMap;

use crate::api::{Channel, Chat, Profile, Team};
use crate::utils::truncate_name;

// memberRole: 1 is a member, 2 an owner. Owners always moderate.
const OWNER: u64 = 2;
// channelPostPermissions, Graph's userNewMessageRestriction "moderators"
const MODERATORS_ONLY: u64 = 1;
// generalChannelPosting, the General channel's "Only owners can post messages"
const OWNERS_ONLY: u64 = 2;

// Why I can't post in the channel, shown where the message box would be
pub fn channel_restriction(team: &Team, channel: &Channel) -> Option<&'static str> {
    if team.is_archived == Some(true) || channel.is_archived == Some(true) {
        return Some("This channel is archived, it can only be read");
    }

    let is_owner = team.member_role == Some(OWNER) || channel.member_role == Some(OWNER);
    if is_owner {
        return None;
    }

    if channel.is_general == Some(true) {
        let posting = team.team_settings.as_ref().and_then(|settings| settings.general_channel_posting);
        return (posting == Some(OWNERS_ONLY)).then_some("Only owners can post in this channel");
    }

    let posting = channel
        .channel_settings
        .as_ref()
        .and_then(|settings| settings.channel_post_permissions);
    (posting == Some(MODERATORS_ONLY) && channel.is_moderator != Some(true))
        .then_some("Only moderators can start a post in this channel")
}

// Why I can't write in the chat, shown where the message box would be
pub fn chat_restriction(chat: &Chat) -> Option<&'static str> {
    let closed = chat.is_messaging_disabled == Some(true)
        || chat.is_disabled == Some(true)
        || chat.is_conversation_deleted == Some(true)
        || chat.conversation_blocked_at.is_some_and(|blocked_at| blocked_at != 0);
    closed.then_some("You can't send messages in this chat")
}

// Cut so the placeholder stays on one line
const PLACEHOLDER_TARGET_LENGTH: usize = 40;
// A group lists two names, each cut shorter so "and N others" still fits
const PLACEHOLDER_GROUP_NAME_LENGTH: usize = 16;

pub fn chat_placeholder(chat: &Chat, my_id: &str, users: &HashMap<String, Profile>) -> String {
    if let Some(title) = chat.title.as_deref().map(str::trim).filter(|title| !title.is_empty()) {
        return placeholder(title);
    }

    let others: Vec<Option<&String>> = chat
        .members
        .iter()
        .map(|member| member.mri.replace("8:orgid:", ""))
        .filter(|member_id| member_id != my_id)
        .map(|member_id| users.get(&member_id).and_then(|profile| profile.display_name.as_ref()))
        .collect();
    if others.is_empty() {
        return "Message yourself".to_string();
    }

    // Names still loading count among the others; with none known it stays plain
    let names: Vec<&String> = others.iter().flatten().take(2).copied().collect();
    let rest = others.len() - names.len();
    match (names.as_slice(), rest) {
        ([], _) => "Message".to_string(),
        ([name], 0) => placeholder(name),
        _ => {
            let names: Vec<String> = names
                .iter()
                .map(|name| truncate_name(name.to_string(), PLACEHOLDER_GROUP_NAME_LENGTH))
                .collect();
            match rest {
                0 => format!("Message {}", names.join(" and ")),
                1 => format!("Message {} and 1 other", names.join(", ")),
                _ => format!("Message {} and {rest} others", names.join(", ")),
            }
        }
    }
}

pub fn channel_placeholder(channel: &Channel) -> String {
    match channel.display_name.trim().trim_start_matches('#') {
        "" => "Message".to_string(),
        name => placeholder(&format!("#{name}")),
    }
}

fn placeholder(target: &str) -> String {
    format!("Message {}", truncate_name(target.to_string(), PLACEHOLDER_TARGET_LENGTH))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    // Shaped like the teams/users/me response
    fn team(changes: Value) -> Team {
        let mut team = json!({
            "id": "19:team@thread.tacv2",
            "displayName": "Contoso",
            "channels": [],
            "teamSiteInformation": { "groupId": "g" },
            "pictureETag": "\"e\"",
            "isArchived": false,
            "memberRole": 1,
            "teamSettings": { "generalChannelPosting": 0 },
        });
        team.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        serde_json::from_value(team).unwrap()
    }

    fn channel(changes: Value) -> Channel {
        let mut channel = json!({
            "id": "19:channel@thread.tacv2",
            "displayName": "Contoso Web Dev",
            "isGeneral": false,
            "isArchived": false,
            "isModerator": false,
            "memberRole": 1,
        });
        channel.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        serde_json::from_value(channel).unwrap()
    }

    fn moderated() -> Value {
        json!({ "channelSettings": { "channelPostPermissions": 1, "channelReplyPermissions": 0 } })
    }

    #[test]
    fn closes_moderated_channels_to_members() {
        assert!(channel_restriction(&team(json!({})), &channel(moderated())).is_some());
    }

    #[test]
    fn keeps_moderated_channels_open_to_moderators_and_owners() {
        let mut as_moderator = moderated();
        as_moderator["isModerator"] = json!(true);
        assert_eq!(channel_restriction(&team(json!({})), &channel(as_moderator)), None);

        let team_owner = team(json!({ "memberRole": 2 }));
        assert_eq!(channel_restriction(&team_owner, &channel(moderated())), None);

        let mut channel_owner = moderated();
        channel_owner["memberRole"] = json!(2);
        assert_eq!(channel_restriction(&team(json!({})), &channel(channel_owner)), None);
    }

    #[test]
    fn keeps_channels_without_moderation_open() {
        let team = team(json!({}));
        assert_eq!(channel_restriction(&team, &channel(json!({}))), None);
        let everyone = json!({ "channelSettings": { "channelPostPermissions": 0 } });
        assert_eq!(channel_restriction(&team, &channel(everyone)), None);
    }

    #[test]
    fn closes_a_general_channel_only_owners_post_in() {
        let owners_only = team(json!({ "teamSettings": { "generalChannelPosting": 2 } }));
        let general = channel(json!({ "isGeneral": true }));
        assert!(channel_restriction(&owners_only, &general).is_some());
        assert_eq!(channel_restriction(&team(json!({})), &general), None);

        let as_owner = team(json!({ "memberRole": 2, "teamSettings": { "generalChannelPosting": 2 } }));
        assert_eq!(channel_restriction(&as_owner, &general), None);
    }

    #[test]
    fn closes_archived_teams_and_channels() {
        let archived_team = team(json!({ "isArchived": true, "memberRole": 2 }));
        assert!(channel_restriction(&archived_team, &channel(json!({}))).is_some());
        assert!(channel_restriction(&team(json!({})), &channel(json!({ "isArchived": true }))).is_some());
    }

    #[test]
    fn opens_channels_cached_before_the_settings_were_kept() {
        let team: Team = serde_json::from_value(json!({
            "id": "t", "displayName": "T", "channels": [], "teamSiteInformation": { "groupId": "g" },
            "pictureETag": "\"e\"",
        }))
        .unwrap();
        let channel: Channel = serde_json::from_value(json!({ "id": "c", "displayName": "C" })).unwrap();
        assert_eq!(channel_restriction(&team, &channel), None);
    }

    #[test]
    fn closes_disabled_and_blocked_chats() {
        let chat = |changes: Value| -> Chat {
            let mut chat = json!({
                "id": "19:chat@thread.v2",
                "members": [],
                "isMessagingDisabled": false,
                "isDisabled": false,
                "isConversationDeleted": false,
                "conversationBlockedAt": 0,
            });
            chat.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
            serde_json::from_value(chat).unwrap()
        };
        assert_eq!(chat_restriction(&chat(json!({}))), None);
        for closed in [
            json!({ "isMessagingDisabled": true }),
            json!({ "isDisabled": true }),
            json!({ "isConversationDeleted": true }),
            json!({ "conversationBlockedAt": 1793307077983u64 }),
        ] {
            assert!(chat_restriction(&chat(closed.clone())).is_some(), "{closed}");
        }
    }

    fn people(names: &[(&str, &str)]) -> HashMap<String, Profile> {
        names
            .iter()
            .map(|(id, name)| {
                let profile =
                    Profile { id: id.to_string(), display_name: Some(name.to_string()), ..Default::default() };
                (id.to_string(), profile)
            })
            .collect()
    }

    fn chat_with(title: Option<&str>, member_ids: &[&str]) -> Chat {
        let members: Vec<Value> =
            member_ids.iter().map(|id| json!({ "mri": format!("8:orgid:{id}") })).collect();
        serde_json::from_value(json!({ "id": "19:chat@thread.v2", "title": title, "members": members }))
            .unwrap()
    }

    #[test]
    fn names_who_the_chat_message_goes_to() {
        let users =
            people(&[("me", "Marta"), ("a", "Ana García"), ("b", "Bob"), ("c", "Carl"), ("d", "Dana")]);
        let placeholder = |title, members: &[&str]| chat_placeholder(&chat_with(title, members), "me", &users);

        assert_eq!(placeholder(None, &["me", "a"]), "Message Ana García");
        assert_eq!(placeholder(None, &["me", "a", "b"]), "Message Ana García and Bob");
        assert_eq!(placeholder(None, &["me", "a", "b", "c"]), "Message Ana García, Bob and 1 other");
        assert_eq!(placeholder(None, &["me", "a", "b", "c", "d"]), "Message Ana García, Bob and 2 others");
        assert_eq!(placeholder(Some("Release sync"), &["me", "a", "b"]), "Message Release sync");
        assert_eq!(placeholder(Some("  "), &["me", "a"]), "Message Ana García");
        assert_eq!(placeholder(None, &["me"]), "Message yourself");
    }

    #[test]
    fn stays_plain_until_the_names_load() {
        let users = people(&[("b", "Bob")]);
        let placeholder = |members: &[&str]| chat_placeholder(&chat_with(None, members), "me", &users);

        assert_eq!(placeholder(&["me", "unknown"]), "Message");
        assert_eq!(placeholder(&["me", "unknown", "b"]), "Message Bob and 1 other");
    }

    #[test]
    fn cuts_long_names_to_one_line() {
        let long = "A meeting title that goes on and on and on for a while";
        let placeholder = chat_placeholder(&chat_with(Some(long), &["me"]), "me", &HashMap::new());
        assert!(placeholder.ends_with("...") && placeholder.len() < long.len(), "{placeholder}");

        let users = people(&[("a", "Maximiliano Fernández-Ortega"), ("b", "Bob"), ("c", "Carl")]);
        let placeholder = chat_placeholder(&chat_with(None, &["me", "a", "b", "c"]), "me", &users);
        assert!(placeholder.ends_with("and 1 other"), "{placeholder}");
    }

    #[test]
    fn names_the_channel_with_a_hash() {
        let channel = |name: &str| -> Channel {
            serde_json::from_value(json!({ "id": "c", "displayName": name })).unwrap()
        };
        assert_eq!(channel_placeholder(&channel("General")), "Message #General");
        assert_eq!(channel_placeholder(&channel("#random")), "Message #random");
        assert_eq!(channel_placeholder(&channel(" ")), "Message");
    }
}
