use std::sync::OnceLock;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use super::cache::DiskCache;

pub(crate) const MAX_DOWNLOAD: u64 = 20 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);
const USER_AGENT: &str = concat!("voile-visitor/", env!("CARGO_PKG_VERSION"));

fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(TOTAL_TIMEOUT))
            .user_agent(USER_AGENT)
            .build()
            .into()
    })
}

pub(crate) fn remote(
    url: &str,
    refresh: bool,
    cache: Option<&DiskCache>,
) -> Result<Vec<u8>, String> {
    let cached = cache.and_then(|cache| cache.read(url));
    if let Some(cached) = &cached
        && cached.fresh
        && !refresh
    {
        return Ok(cached.bytes.clone());
    }
    match download(url) {
        Ok(bytes) => {
            if let Some(cache) = cache {
                cache.write(url, &bytes);
            }
            Ok(bytes)
        }
        Err(reason) => cached.map(|cached| cached.bytes).ok_or(reason),
    }
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut response = agent().get(url).call().map_err(describe)?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .map_err(describe)
}

fn describe(error: ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(404 | 410) => "網路上找不到這張圖".to_owned(),
        ureq::Error::StatusCode(code) => format!("伺服器回應 {code}"),
        ureq::Error::Timeout(_) => "下載逾時".to_owned(),
        ureq::Error::HostNotFound => "找不到伺服器（可能沒有連上網路）".to_owned(),
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "無法連線".to_owned(),
        ureq::Error::BodyExceedsLimit(_) => "檔案太大（超過 20 MB）".to_owned(),
        other => format!("下載失敗：{other}"),
    }
}
