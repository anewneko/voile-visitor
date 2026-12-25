use thiserror::Error;

use crate::language::localized;

/// 輸入的網域無效。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HostError {
    /// 沒有輸入網域。
    #[error("請輸入網域，例如 example.com")]
    Empty,
    /// 含有網域不能用的字元。
    #[error("「{0}」不是有效的網域")]
    Invalid(String),
}

localized! {
    HostError {
        Empty => {
            en: "Enter a domain, such as example.com",
            ja: "ドメインを入力してください（例：example.com）",
        },
        Invalid(host) => {
            en: "\"{host}\" isn't a valid domain",
            ja: "「{host}」は有効なドメインではありません",
        },
    }
}

/// 取出網址的主機（小寫，不含帳號、連接埠與路徑）。不是 `scheme://` 開頭的網址時為 `None`。
pub fn host_of(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let host = authority_host(rest);
    (!host.is_empty()).then_some(host)
}

/// 把使用者輸入的網域或網址正規化成網域：去掉前後空白、scheme、帳號、連接埠、路徑、
/// 開頭的 `*.`／`.` 與結尾的 `.`，轉成小寫。
pub fn normalize_host(input: &str) -> Result<String, HostError> {
    let trimmed = input.trim();
    let rest = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let rest = rest.trim_start_matches("*.").trim_start_matches('.');
    let host = authority_host(rest);
    if host.is_empty() {
        return Err(HostError::Empty);
    }
    if is_valid(&host) {
        Ok(host)
    } else {
        Err(HostError::Invalid(trimmed.to_owned()))
    }
}

pub(super) fn covers(trusted: &str, host: &str) -> bool {
    host == trusted
        || host
            .strip_suffix(trusted)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

fn authority_host(rest: &str) -> String {
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host_port.strip_prefix('[') {
        Some(inner) => inner
            .split_once(']')
            .map_or(host_port, |(address, _)| &host_port[..address.len() + 2]),
        None => host_port.split(':').next().unwrap_or_default(),
    };
    host.trim_end_matches('.').to_lowercase()
}

fn is_valid(host: &str) -> bool {
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return !inner.is_empty() && inner.chars().all(|c| c.is_ascii_hexdigit() || c == ':');
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    })
}
