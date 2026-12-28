use std::collections::BTreeSet;

pub const DEFAULT_PORT: u16 = 40615;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Access {
    #[default]
    None,
    Selected(BTreeSet<String>),
    All,
}

impl Access {
    pub fn allows(&self, conversation_id: &str) -> bool {
        match self {
            Access::None => false,
            Access::Selected(ids) => ids.contains(conversation_id),
            Access::All => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationKind {
    Chat,
    Meeting,
    Channel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentPolicy {
    pub enabled: bool,
    pub port: u16,
    pub chats: Access,
    pub channels: Access,
    pub write: bool,
    pub review: bool,
    pub calendar: bool,
    pub transcripts: bool,
    pub meetings: bool,
    /// Optional exact hostname for a user's own reverse proxy (#690).
    pub allowed_host: Option<String>,
    /// Conversations with a running write window: readable and writable while it lasts.
    pub granted: BTreeSet<String>,
}

impl Default for AgentPolicy {
    fn default() -> Self {
        AgentPolicy {
            enabled: false,
            port: DEFAULT_PORT,
            chats: Access::None,
            channels: Access::None,
            write: false,
            review: true,
            calendar: false,
            transcripts: false,
            meetings: false,
            allowed_host: None,
            granted: BTreeSet::new(),
        }
    }
}

/// Strips an optional `http://` or `https://` scheme and trailing slash from a reverse-proxy
/// hostname, lowercasing the result. Rejects wildcards, paths, query/fragment, userinfo, and spaces.
pub fn normalize_allowed_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let host = without_scheme.trim_end_matches('/');
    if host.contains(['*', '/', '?', '#', '@']) {
        return None;
    }
    let authority = host.parse::<axum::http::uri::Authority>().ok()?;
    let port_is_valid =
        authority.host() == host || authority.port_u16().is_some_and(|port| port > 0);
    (!authority.host().is_empty() && port_is_valid).then(|| host.to_owned())
}

/// What the user typed into the URL field: the proxy host it names, `None` when it is this
/// computer's own address (or empty), or `Err` when it is not an MCP URL.
pub fn allowed_host_from_url(url: &str, port: u16) -> Result<Option<String>, ()> {
    let url = url.trim();
    if url.is_empty() {
        return Ok(None);
    }
    let lower = url.to_ascii_lowercase();
    let (scheme, rest) = if let Some(rest) = lower.strip_prefix("http://") {
        (Some("http"), rest)
    } else if let Some(rest) = lower.strip_prefix("https://") {
        (Some("https"), rest)
    } else {
        (None, lower.as_str())
    };
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if !matches!(path, "" | "mcp" | "mcp/") {
        return Err(());
    }
    let host = normalize_allowed_host(authority).ok_or(())?;
    let local = ["127.0.0.1".to_owned(), "localhost".to_owned()]
        .iter()
        .any(|name| host == *name || host == format!("{name}:{port}"));
    // The setting keeps no scheme: a typed one the field would show differently is refused, so
    // the field never changes what the user wrote.
    let shown = if !local && proxy_endpoint_url(&host).starts_with("https://") {
        "https"
    } else {
        "http"
    };
    if scheme.is_some_and(|scheme| scheme != shown) {
        return Err(());
    }
    Ok((!local).then_some(host))
}

/// The MCP URL as seen through the proxy host, for the settings page to show and copy. The host
/// carries no scheme: an IP address is taken as a port proxy on plain `http`, a name as a reverse
/// proxy that ends TLS.
pub fn proxy_endpoint_url(host: &str) -> String {
    let name = host
        .parse::<axum::http::uri::Authority>()
        .map(|authority| authority.host().trim_matches(['[', ']']).to_owned())
        .unwrap_or_default();
    let scheme = if name.parse::<std::net::IpAddr>().is_ok() {
        "http"
    } else {
        "https"
    };
    format!("{scheme}://{host}/mcp")
}

impl AgentPolicy {
    pub fn access(&self, kind: ConversationKind) -> &Access {
        match kind {
            ConversationKind::Chat | ConversationKind::Meeting => &self.chats,
            ConversationKind::Channel => &self.channels,
        }
    }

    pub fn can_read(&self, kind: ConversationKind, conversation_id: &str) -> bool {
        self.enabled
            && (self.access(kind).allows(conversation_id) || self.granted.contains(conversation_id))
    }

    pub fn can_write(&self, kind: ConversationKind, conversation_id: &str) -> bool {
        self.can_read(kind, conversation_id)
            && (self.write || self.granted.contains(conversation_id))
    }

    pub fn can_organize_meetings(&self) -> bool {
        self.enabled && self.meetings
    }

    pub fn can_read_any_kind(&self, conversation_id: &str) -> bool {
        self.enabled
            && (self.chats.allows(conversation_id)
                || self.channels.allows(conversation_id)
                || self.granted.contains(conversation_id))
    }

    pub fn readable_ids<'a>(
        &self,
        kind: ConversationKind,
        conversation_ids: impl IntoIterator<Item = &'a str>,
    ) -> Vec<String> {
        conversation_ids
            .into_iter()
            .filter(|conversation_id| self.can_read(kind, conversation_id))
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_url_field_gives_the_proxy_host_or_none_for_this_computer() {
        assert_eq!(
            allowed_host_from_url("http://192.168.1.10:40615/mcp", 40615),
            Ok(Some("192.168.1.10:40615".to_owned()))
        );
        assert_eq!(
            allowed_host_from_url(" HTTPS://Teams.Example.com/mcp/ ", 40615),
            Ok(Some("teams.example.com".to_owned()))
        );
        assert_eq!(
            allowed_host_from_url("192.168.1.10:40615", 40615),
            Ok(Some("192.168.1.10:40615".to_owned()))
        );
        for local in [
            "",
            "http://127.0.0.1:40615/mcp",
            "http://localhost:40615/mcp",
        ] {
            assert_eq!(allowed_host_from_url(local, 40615), Ok(None), "{local}");
        }
        for wrong in [
            // A scheme the field would show differently is refused, not rewritten.
            "https://192.168.1.10:40615/mcp",
            "http://teams.example.com/mcp",
            "https://127.0.0.1:40615/mcp",
            "http://192.168.1.10:40615/other",
            "http://*.example.com/mcp",
            "http://user@host/mcp",
            "http://host:0/mcp",
        ] {
            assert_eq!(allowed_host_from_url(wrong, 40615), Err(()), "{wrong}");
        }
    }

    #[test]
    fn the_proxy_url_is_plain_http_for_an_address_and_https_for_a_name() {
        assert_eq!(
            proxy_endpoint_url("192.168.1.10:40615"),
            "http://192.168.1.10:40615/mcp"
        );
        assert_eq!(
            proxy_endpoint_url("[fd00::25]:40615"),
            "http://[fd00::25]:40615/mcp"
        );
        assert_eq!(
            proxy_endpoint_url("teams.example.com"),
            "https://teams.example.com/mcp"
        );
        assert_eq!(
            proxy_endpoint_url("teams.example.com:8443"),
            "https://teams.example.com:8443/mcp"
        );
    }

    fn selected(ids: &[&str]) -> Access {
        Access::Selected(ids.iter().map(|id| (*id).to_owned()).collect())
    }

    fn policy(chats: Access, channels: Access, write: bool) -> AgentPolicy {
        AgentPolicy {
            enabled: true,
            chats,
            channels,
            write,
            ..AgentPolicy::default()
        }
    }

    #[test]
    fn a_write_window_opens_one_conversation_for_reading_and_writing() {
        let mut policy = policy(Access::None, Access::None, false);
        policy.granted.insert("c1".to_owned());
        assert!(policy.can_read(ConversationKind::Chat, "c1"));
        assert!(policy.can_write(ConversationKind::Channel, "c1"));
        assert!(policy.can_read_any_kind("c1"));
        assert!(!policy.can_read(ConversationKind::Chat, "c2"));
        policy.enabled = false;
        assert!(!policy.can_write(ConversationKind::Chat, "c1"));
    }

    #[test]
    fn read_and_write_follow_scope_and_flags() {
        use ConversationKind::{Channel, Chat, Meeting};
        let cases = [
            (
                policy(Access::None, Access::None, true),
                Chat,
                "a",
                false,
                false,
            ),
            (
                policy(Access::All, Access::None, false),
                Chat,
                "a",
                true,
                false,
            ),
            (
                policy(Access::All, Access::None, true),
                Chat,
                "a",
                true,
                true,
            ),
            (
                policy(selected(&["a"]), Access::None, true),
                Chat,
                "a",
                true,
                true,
            ),
            (
                policy(selected(&["a"]), Access::None, true),
                Chat,
                "b",
                false,
                false,
            ),
            (
                policy(selected(&["a"]), Access::None, true),
                Meeting,
                "a",
                true,
                true,
            ),
            (
                policy(selected(&["a"]), Access::None, true),
                Channel,
                "a",
                false,
                false,
            ),
            (
                policy(Access::None, Access::All, true),
                Channel,
                "a",
                true,
                true,
            ),
            (
                policy(Access::All, selected(&["c"]), false),
                Channel,
                "d",
                false,
                false,
            ),
        ];
        for (policy, kind, id, read, write) in cases {
            assert_eq!(policy.can_read(kind, id), read, "{kind:?} {id}");
            assert_eq!(policy.can_write(kind, id), write, "{kind:?} {id}");
        }
    }

    #[test]
    fn disabled_policy_allows_nothing() {
        let policy = AgentPolicy {
            enabled: false,
            chats: Access::All,
            channels: Access::All,
            write: true,
            ..AgentPolicy::default()
        };
        assert!(!policy.can_read(ConversationKind::Chat, "a"));
        assert!(!policy.can_write(ConversationKind::Channel, "a"));
    }

    #[test]
    fn default_is_closed() {
        let policy = AgentPolicy::default();
        assert_eq!(policy.port, DEFAULT_PORT);
        assert!(
            !policy.enabled
                && !policy.write
                && policy.review
                && !policy.calendar
                && !policy.transcripts
        );
        assert_eq!(policy.chats, Access::None);
        assert_eq!(policy.channels, Access::None);
    }

    #[test]
    fn readable_ids_keeps_only_allowed() {
        let policy = policy(selected(&["a", "c"]), Access::None, false);
        assert_eq!(
            policy.readable_ids(ConversationKind::Chat, ["a", "b", "c"]),
            ["a", "c"]
        );
    }

    #[test]
    fn normalize_allowed_host_cleans_and_rejects_invalid_values() {
        assert_eq!(
            normalize_allowed_host("HTTPS://Teams.Example.com/"),
            Some("teams.example.com".to_owned())
        );
        assert_eq!(
            normalize_allowed_host("teams.example.com:8443"),
            Some("teams.example.com:8443".to_owned())
        );
        assert_eq!(normalize_allowed_host(""), None);
        assert_eq!(normalize_allowed_host("*.example.com"), None);
        assert_eq!(
            normalize_allowed_host("https://teams.example.com/mcp"),
            None
        );
        assert_eq!(normalize_allowed_host("user@teams.example.com"), None);
        assert_eq!(normalize_allowed_host("teams.example.com?a=1"), None);
        for port in ["abc", "99999", "0", ""] {
            assert_eq!(
                normalize_allowed_host(&format!("teams.example.com:{port}")),
                None
            );
        }
        assert_eq!(normalize_allowed_host("two hosts"), None);
    }
}
