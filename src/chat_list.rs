use crate::NavTarget;
use crate::api::{Channel, Chat, Message, Team};

// One row of the Chats list: a chat, or a team channel that is there because it has unread posts
#[derive(Debug, Clone, Copy)]
pub enum ChatListEntry<'a> {
    Chat(&'a Chat),
    Channel(&'a Team, &'a Channel),
}

impl<'a> ChatListEntry<'a> {
    pub fn id(&self) -> &'a str {
        match self {
            ChatListEntry::Chat(chat) => &chat.id,
            ChatListEntry::Channel(_, channel) => &channel.id,
        }
    }

    pub fn is_unread(&self) -> bool {
        match self {
            ChatListEntry::Chat(chat) => chat.is_read == Some(false),
            ChatListEntry::Channel(_, channel) => is_unread_channel(channel),
        }
    }

    pub fn target(&self) -> NavTarget {
        match self {
            ChatListEntry::Chat(chat) => NavTarget::Chat(chat.id.clone()),
            ChatListEntry::Channel(team, channel) => {
                NavTarget::ChannelInChats(team.id.clone(), channel.id.clone())
            }
        }
    }

    fn last_message(&self) -> Option<&'a Message> {
        match self {
            ChatListEntry::Chat(chat) => chat.last_message.as_ref(),
            ChatListEntry::Channel(_, channel) => channel.last_message.as_ref(),
        }
    }
}

// Teams flags channels nobody ever posted in as unread too, so those need a last message. Muted
// and hidden channels stay out, like they stay grey in the team list.
pub fn is_unread_channel(channel: &Channel) -> bool {
    channel.is_message_read == Some(false) && is_followed_channel(channel) && channel.last_message.is_some()
}

// Neither muted nor hidden in Teams. A channel without the flag counts as shown.
pub fn is_followed_channel(channel: &Channel) -> bool {
    !channel.is_muted.unwrap_or(false) && channel.is_favorite != Some(false)
}

pub struct ChatList<'a> {
    pub unread: Vec<ChatListEntry<'a>>,
    pub read: Vec<ChatListEntry<'a>>,
}

impl<'a> ChatList<'a> {
    pub fn entries(&self) -> impl Iterator<Item = &ChatListEntry<'a>> {
        self.unread.iter().chain(self.read.iter())
    }
}

// Unread chats and channels of every team first, newest first, then the read chats in their own
// order. `kept` stays in the unread part after it is read, so the open conversation doesn't jump
// away, and a channel opened from the quick switcher shows up there too.
pub fn chat_list<'a>(chats: &'a [Chat], teams: &'a [Team], kept: Option<&str>) -> ChatList<'a> {
    let is_kept = |id: &str| kept == Some(id);
    let mut unread = vec![];
    let mut read = vec![];

    for chat in chats {
        let entry = ChatListEntry::Chat(chat);
        if entry.is_unread() || is_kept(&chat.id) {
            unread.push(entry);
        } else {
            read.push(entry);
        }
    }

    for team in teams {
        for channel in &team.channels {
            if is_unread_channel(channel) || is_kept(&channel.id) {
                unread.push(ChatListEntry::Channel(team, channel));
            }
        }
    }

    // Stable, so entries without a time keep their order at the end
    unread.sort_by_key(|entry| std::cmp::Reverse(entry.last_message().and_then(message_time)));

    ChatList { unread, read }
}

fn message_time(message: &Message) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    message
        .original_arrival_time
        .as_deref()
        .or(message.compose_time.as_deref())
        .and_then(|time| chrono::DateTime::parse_from_rfc3339(time).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::TeamSiteInformation;

    fn message(time: &str) -> Message {
        serde_json::from_value(serde_json::json!({
            "from": "8:orgid:someone",
            "originalarrivaltime": time,
        }))
        .unwrap()
    }

    fn chat(id: &str, is_read: bool, time: &str) -> Chat {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "members": [],
            "isRead": is_read,
        }))
        .map(|chat: Chat| Chat {
            last_message: Some(message(time)),
            ..chat
        })
        .unwrap()
    }

    fn channel(id: &str, is_read: bool, last_message: Option<&str>) -> Channel {
        Channel {
            id: id.to_string(),
            display_name: id.to_string(),
            is_message_read: Some(is_read),
            is_muted: Some(false),
            is_favorite: None,
            last_message: last_message.map(message),
            is_shared: None,
            tenant_id: None,
            is_general: None,
            is_archived: None,
            is_moderator: None,
            member_role: None,
            channel_settings: None,
        }
    }

    fn team(channels: Vec<Channel>) -> Team {
        Team {
            id: "team".to_string(),
            channels,
            smtp_address: None,
            team_site_information: TeamSiteInformation {
                group_id: "group".to_string(),
            },
            display_name: "Team".to_string(),
            picture_e_tag: None,
            tenant_id: None,
            is_archived: None,
            member_role: None,
            team_settings: None,
        }
    }

    fn ids<'a>(entries: &[ChatListEntry<'a>]) -> Vec<&'a str> {
        entries.iter().map(|entry| entry.id()).collect()
    }

    #[test]
    fn puts_unread_chats_and_channels_first_newest_first() {
        let chats = vec![
            chat("read-chat", true, "2026-10-29T10:00:00Z"),
            chat("old-unread-chat", false, "2026-10-29T09:00:00Z"),
            chat("new-unread-chat", false, "2026-10-29T12:00:00Z"),
        ];
        let teams = vec![team(vec![
            channel("read-channel", true, Some("2026-10-29T13:00:00Z")),
            channel("unread-channel", false, Some("2026-10-29T11:00:00Z")),
            channel("never-posted-in", false, None),
        ])];

        let list = chat_list(&chats, &teams, None);

        assert_eq!(
            ids(&list.unread),
            ["new-unread-chat", "unread-channel", "old-unread-chat"]
        );
        assert_eq!(ids(&list.read), ["read-chat"]);
    }

    #[test]
    fn keeps_the_open_conversation_with_the_unread_ones() {
        let chats = vec![
            chat("read-chat", true, "2026-10-29T10:00:00Z"),
            chat("opened-chat", true, "2026-10-29T08:00:00Z"),
        ];
        let teams = vec![team(vec![channel("read-channel", true, None)])];

        let list = chat_list(&chats, &teams, Some("opened-chat"));
        assert_eq!(ids(&list.unread), ["opened-chat"]);

        let list = chat_list(&chats, &teams, Some("read-channel"));
        assert_eq!(ids(&list.unread), ["read-channel"]);
        assert_eq!(ids(&list.read), ["read-chat", "opened-chat"]);
    }

    #[test]
    fn leaves_muted_channels_out() {
        let mut muted = channel("muted", false, Some("2026-10-29T10:00:00Z"));
        muted.is_muted = Some(true);
        let teams = vec![team(vec![muted])];

        assert!(chat_list(&[], &teams, None).unread.is_empty());
    }

    #[test]
    fn leaves_hidden_channels_out() {
        let mut hidden = channel("hidden", false, Some("2026-10-29T10:00:00Z"));
        hidden.is_favorite = Some(false);
        let mut shown = channel("shown", false, Some("2026-10-29T09:00:00Z"));
        shown.is_favorite = Some(true);
        let teams = vec![team(vec![hidden, shown])];

        assert_eq!(ids(&chat_list(&[], &teams, None).unread), ["shown"]);
    }

    #[test]
    fn keeps_a_hidden_channel_while_it_is_open() {
        let mut hidden = channel("hidden", false, Some("2026-10-29T10:00:00Z"));
        hidden.is_favorite = Some(false);
        let teams = vec![team(vec![hidden])];

        assert_eq!(ids(&chat_list(&[], &teams, Some("hidden")).unread), ["hidden"]);
    }
}
