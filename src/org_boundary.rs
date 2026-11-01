// Keeps everything from outside the organization out of the app: chats with people of other
// tenants or consumer accounts, message requests, guests from outside the group, and teams or
// shared channels hosted elsewhere. It fails closed, whatever doesn't say it belongs to my
// tenant or the group's is left out.
use crate::api::{AccessToken, CLIENT, Channel, Chat, ChatMember, Profile, UserDetails};
use crate::settings::GroupDomain;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::RwLock;

// The rest of the group (Settings › Organization) are colleagues, whether they chat from their
// own tenant or as guests in mine
static GROUP: RwLock<Vec<GroupDomain>> = RwLock::new(Vec::new());

pub fn set_group(group: &[GroupDomain]) {
    *GROUP.write().unwrap() = group.to_vec();
}

fn is_group_tenant(tenant: &str) -> bool {
    GROUP.read().unwrap().iter().any(|group| group.tenant == tenant)
}

fn is_group_domain(domain: &str) -> bool {
    GROUP.read().unwrap().iter().any(|group| group.domain.eq_ignore_ascii_case(domain))
}

// Microsoft's sign-in metadata for a domain names its tenant: issuer https://login.microsoftonline.com/<tid>/v2.0
pub async fn tenant_of_domain(domain: &str) -> Result<String, String> {
    let url = format!("https://login.microsoftonline.com/{domain}/v2.0/.well-known/openid-configuration");
    let not_found = || format!("No Microsoft organization signs in with {domain}");
    let response = CLIENT.get(url).send().await.map_err(|error| error.to_string())?;
    let metadata: Value = response.json().await.map_err(|_| not_found())?;
    tenant_of_metadata(&metadata).ok_or_else(not_found)
}

fn tenant_of_metadata(metadata: &Value) -> Option<String> {
    metadata
        .get("issuer")?
        .as_str()?
        .strip_prefix("https://login.microsoftonline.com/")?
        .split('/')
        .next()
        .filter(|tenant| !tenant.is_empty())
        .map(str::to_string)
}

fn is_trusted_tenant(tenant: &str, home: &str) -> bool {
    tenant == home || is_group_tenant(tenant)
}

// My tenant, from the tid claim of an access token
pub fn home_tenant(token: &AccessToken) -> Option<String> {
    let payload = token.value.split('.').nth(1)?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    claims.get("tid")?.as_str().map(str::to_string)
}

pub fn retain_internal(details: &mut UserDetails, home: &str) {
    details.chats.retain(|chat| is_internal_chat(chat, home));
    details
        .teams
        .retain(|team| team.tenant_id.as_deref().is_some_and(|tenant| is_trusted_tenant(tenant, home)));
    for team in &mut details.teams {
        team.channels.retain(|channel| is_internal_channel(channel, home));
    }
}

fn is_internal_chat(chat: &Chat, home: &str) -> bool {
    // Teams may mark chats with the group's tenants external too
    let reaches_group = chat.tenant_id.as_deref().is_some_and(is_group_tenant)
        || chat.members.iter().any(|member| member.tenant_id.as_deref().is_some_and(is_group_tenant));

    chat.tenant_id.as_deref().is_some_and(|tenant| is_trusted_tenant(tenant, home))
        && chat.added_by_tenant_id.as_deref().is_none_or(|tenant| is_trusted_tenant(tenant, home))
        && (chat.is_external != Some(true) || reaches_group)
        && chat.interop_type.unwrap_or(0) == 0
        && chat.is_sms_thread != Some(true)
        && !chat
            .relationship_state
            .as_ref()
            .is_some_and(|state| state.in_quarantine == Some(true))
        && chat.members.iter().all(|member| is_internal_member(member, home))
}

// Federated users are 8:orgid too, only their tenant tells them apart
fn is_internal_member(member: &ChatMember, home: &str) -> bool {
    member.mri.starts_with("8:orgid:")
        && member.tenant_id.as_deref().is_none_or(|tenant| is_trusted_tenant(tenant, home))
}

// Guests are in my tenant, but named after their own address: someone_example.com#EXT#@tenant
pub fn is_outside_guest(profile: &Profile) -> bool {
    let Some((address, _)) = profile
        .user_principal_name
        .as_deref()
        .and_then(|upn| upn.split_once("#EXT#"))
    else {
        return false;
    };
    let Some((_, domain)) = address.rsplit_once('_') else {
        return true;
    };
    !is_group_domain(domain)
}

pub fn has_outside_guests(chat: &Chat, users: &HashMap<String, Profile>) -> bool {
    chat.members.iter().any(|member| {
        member
            .mri
            .strip_prefix("8:orgid:")
            .and_then(|id| users.get(id))
            .is_some_and(is_outside_guest)
    })
}

// A shared channel can live in another organization's team
fn is_internal_channel(channel: &Channel, home: &str) -> bool {
    channel.is_shared != Some(true)
        || channel.tenant_id.as_deref().is_some_and(|tenant| is_trusted_tenant(tenant, home))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HOME: &str = "home-tenant";
    const GROUP_TENANT: &str = "group-tenant";

    // Every test sets the same group, so tests running at once don't disturb each other
    fn with_group() {
        set_group(&[
            GroupDomain { domain: "fabrikam.com".to_string(), tenant: GROUP_TENANT.to_string() },
            GroupDomain { domain: "fabrikam.onmicrosoft.com".to_string(), tenant: GROUP_TENANT.to_string() },
        ]);
    }

    fn chat(changes: Value) -> Chat {
        let mut chat = json!({
            "id": "19:a@unq.gbl.spaces",
            "members": [
                {"mri": "8:orgid:me", "role": "Admin"},
                {"mri": "8:orgid:colleague", "role": "Admin"}
            ],
            "isExternal": false,
            "tenantId": HOME,
            "addedByTenantId": HOME,
            "interopType": 0,
            "isSmsThread": false,
            "relationshipState": {"inQuarantine": false}
        });
        for (key, value) in changes.as_object().unwrap() {
            chat[key] = value.clone();
        }
        serde_json::from_value(chat).unwrap()
    }

    #[test]
    fn keeps_chats_among_colleagues() {
        assert!(is_internal_chat(&chat(json!({})), HOME));
        assert!(is_internal_chat(&chat(json!({"relationshipState": null})), HOME));
    }

    #[test]
    fn keeps_chats_with_the_group() {
        with_group();
        const GROUP: &str = GROUP_TENANT;
        let group_member = json!([{"mri": "8:orgid:me"}, {"mri": "8:orgid:x", "tenantId": GROUP}]);
        assert!(is_internal_chat(&chat(json!({"tenantId": GROUP, "members": group_member})), HOME));
        assert!(is_internal_chat(&chat(json!({"members": group_member, "isExternal": true})), HOME));
        assert!(is_internal_chat(&chat(json!({"addedByTenantId": GROUP})), HOME));

        // The group being in it doesn't let anyone else in
        let also_outsider = json!([
            {"mri": "8:orgid:x", "tenantId": GROUP},
            {"mri": "8:orgid:y", "tenantId": "other"}
        ]);
        assert!(!is_internal_chat(&chat(json!({"members": also_outsider, "isExternal": true})), HOME));
    }

    #[test]
    fn drops_chats_touching_another_organization() {
        with_group();
        let external = [
            json!({"isExternal": true}),
            json!({"tenantId": "other"}),
            json!({"tenantId": null}),
            json!({"addedByTenantId": "other"}),
            json!({"interopType": 1}),
            json!({"isSmsThread": true}),
            json!({"relationshipState": {"inQuarantine": true}}),
            json!({"members": [{"mri": "8:orgid:me"}, {"mri": "8:orgid:x", "tenantId": "other"}]}),
            json!({"members": [{"mri": "8:orgid:me"}, {"mri": "8:live:someone"}]}),
            json!({"members": [{"mri": "8:orgid:me"}, {"mri": "8:teamsvisitor:anon"}]}),
        ];
        for changes in external {
            assert!(!is_internal_chat(&chat(changes.clone()), HOME), "{changes}");
        }
    }

    #[test]
    fn drops_shared_channels_hosted_elsewhere() {
        let channel = |shared: bool, tenant: Option<&str>| -> Channel {
            serde_json::from_value(json!({
                "id": "19:c@thread.tacv2",
                "displayName": "General",
                "isShared": shared,
                "tenantId": tenant
            }))
            .unwrap()
        };
        assert!(is_internal_channel(&channel(false, None), HOME));
        assert!(is_internal_channel(&channel(true, Some(HOME)), HOME));
        assert!(!is_internal_channel(&channel(true, Some("other")), HOME));
        assert!(!is_internal_channel(&channel(true, None), HOME));
    }

    fn person(upn: &str) -> Profile {
        Profile {
            id: "someone".to_string(),
            user_principal_name: Some(upn.to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn only_guests_from_outside_the_group_are_outsiders() {
        with_group();
        assert!(!is_outside_guest(&person("ana@contoso.com")));
        assert!(!is_outside_guest(&person("ana_fabrikam.onmicrosoft.com#EXT#@contoso.onmicrosoft.com")));
        assert!(!is_outside_guest(&person("ana.b_Fabrikam.com#EXT#@contoso.onmicrosoft.com")));

        assert!(is_outside_guest(&person("bob_customer.com#EXT#@contoso.onmicrosoft.com")));
        assert!(is_outside_guest(&person("bob_fabrikam.com.evil.example#EXT#@contoso.onmicrosoft.com")));
        assert!(is_outside_guest(&person("fabrikam.com#EXT#@contoso.onmicrosoft.com")));
    }

    #[test]
    fn chats_with_outside_guests_are_found_through_the_directory() {
        let users = HashMap::from([
            ("colleague".to_string(), person("ana@contoso.com")),
            ("guest".to_string(), person("bob_customer.com#EXT#@contoso.onmicrosoft.com")),
        ]);
        assert!(!has_outside_guests(&chat(json!({})), &users));
        let with_guest = chat(json!({"members": [{"mri": "8:orgid:me"}, {"mri": "8:orgid:guest"}]}));
        assert!(has_outside_guests(&with_guest, &users));
    }

    #[test]
    fn reads_the_tenant_from_sign_in_metadata() {
        let metadata = json!({"issuer": "https://login.microsoftonline.com/group-tenant/v2.0"});
        assert_eq!(tenant_of_metadata(&metadata).as_deref(), Some(GROUP_TENANT));
        assert_eq!(tenant_of_metadata(&json!({"error": "invalid_tenant"})), None);
        assert_eq!(tenant_of_metadata(&json!({"issuer": "https://evil.example/group-tenant/v2.0"})), None);
    }

    #[test]
    fn reads_the_tenant_from_the_token() {
        let claims = URL_SAFE_NO_PAD.encode(r#"{"tid":"home-tenant","oid":"me"}"#);
        let token = AccessToken {
            value: format!("header.{claims}.signature"),
            expires: 0,
        };
        assert_eq!(home_tenant(&token).as_deref(), Some(HOME));
    }
}
