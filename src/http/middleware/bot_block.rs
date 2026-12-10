use std::net::IpAddr;

use laravel::cache;
use laravel::http::{Next, StatusCode, middleware};
use laravel::prelude::*;

use crate::config::services::BotBlock;
use crate::services::image_service::constant_time_eq;
use crate::services::redirects::raw_decode;

pub const BLOCK_MINUTES: i64 = 10;
pub const MONITOR_HEADER: &str = "x-monitor-key";

const PROBE_EXTENSIONS: [&str; 21] = [
    ".php", ".asp", ".aspx", ".jsp", ".rb", ".py", ".pl", ".cgi", ".cfm", ".cfc", ".dll", ".exe", ".sh", ".bat",
    ".cmd", ".ps1", ".jar", ".war", ".class", ".lua", ".sql",
];
const PROBE_FRAGMENTS: [&str; 5] = ["xmlrpc", "wp-admin", "wp-login", "wp-content", "../"];

#[middleware]
pub async fn block_bots(request: Request, next: Next) -> Response {
    let config = laravel::config().section::<BotBlock>().clone();

    if !config
        .enabled
        .unwrap_or_else(|| laravel::config().app.env.is_production())
    {
        return next.run(request).await;
    }

    let ip = client_ip(&request);
    if !is_public(ip) || carries_monitor_key(&request, config.monitor_key.as_deref()) {
        return next.run(request).await;
    }

    let key = blocked_key(ip);
    if cache::has(&key).await.unwrap_or(false) {
        return refuse(config.response_code);
    }

    if is_probe(request.path()) {
        cache::put(&key, true, BLOCK_MINUTES.minutes()).await.ok();
        tracing::info!(
            ip = %ip,
            url = %request.uri(),
            country = request.header("cf-ipcountry").unwrap_or_default(),
            "Blocked IP {ip} for {} seconds",
            BLOCK_MINUTES * 60,
        );

        return refuse(config.response_code);
    }

    next.run(request).await
}

pub fn blocked_key(ip: IpAddr) -> String {
    format!("bb-blocked-ip:{ip}")
}

pub fn is_probe(path: &str) -> bool {
    let path = raw_decode(path).to_lowercase();

    PROBE_EXTENSIONS.iter().any(|extension| path.ends_with(extension))
        || PROBE_FRAGMENTS.iter().any(|fragment| path.contains(fragment))
}

fn client_ip(request: &Request) -> IpAddr {
    request
        .header("cf-connecting-ip")
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or_else(|| request.ip())
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();

            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || first == 0
                || first >= 240
                || (first == 100 && (64..128).contains(&second)))
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(mapped) => is_public(IpAddr::V4(mapped)),
            None => !(ip.is_loopback() || ip.is_unspecified() || ip.is_unique_local() || ip.is_unicast_link_local()),
        },
    }
}

fn carries_monitor_key(request: &Request, expected: Option<&str>) -> bool {
    let (Some(expected), Some(sent)) = (expected.filter(|key| !key.is_empty()), request.header(MONITOR_HEADER)) else {
        return false;
    };

    expected == "*" || constant_time_eq(expected, sent)
}

fn refuse(code: u16) -> Response {
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::FORBIDDEN);
    let mut response = status.canonical_reason().unwrap_or("Blocked").into_response();
    *response.status_mut() = status;

    response
}
