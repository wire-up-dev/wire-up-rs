use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

use laravel::http::client::{self, reqwest};
use laravel::stream::StreamExt;
use laravel::time::ToSpan;
use reqwest::Url;

const MAX_REDIRECTS: usize = 3;

#[derive(Debug, thiserror::Error)]
pub enum UrlError {
    #[error("The URL is not valid.")]
    Invalid,
    #[error("The address of this URL could not be found.")]
    NotFound,
    #[error("For security, only public internet addresses can be fetched.")]
    Private,
    #[error("The URL redirected too many times.")]
    TooManyRedirects,
    #[error("The file is larger than the {0} MB limit.")]
    TooLarge(u64),
    #[error("The URL responded with status {0}.")]
    Status(u16),
    #[error("The URL could not be reached.")]
    Unreachable,
}

#[derive(Debug)]
pub struct Fetched {
    pub url: String,
    pub bytes: Vec<u8>,
}

pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(mapped) => is_public_v4(mapped),
            None => is_public_v6(ip),
        },
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();

    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || first == 0
        || first >= 240
        || (first == 100 && (64..128).contains(&second))
        || (first == 198 && (18..20).contains(&second))
        || (first == 192 && second == 0 && ip.octets()[2] == 0))
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();

    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || (segments[0] & 0xffc0) == 0xfe80
        || (segments[0] == 0x2001 && segments[1] == 0x0db8)
        || (segments[0] == 0x0064 && segments[1] == 0xff9b))
}

fn literal_ip(url: &Url) -> Option<IpAddr> {
    url.host_str()?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse()
        .ok()
}

fn parse(url: &str) -> Result<Url, UrlError> {
    let url = Url::parse(url.trim()).map_err(|_| UrlError::Invalid)?;

    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) {
        return Err(UrlError::Invalid);
    }

    Ok(url)
}

async fn public_addresses(url: &Url) -> Result<Vec<SocketAddr>, UrlError> {
    let port = url.port_or_known_default().ok_or(UrlError::Invalid)?;
    let addresses: Vec<SocketAddr> = match literal_ip(url) {
        Some(ip) => vec![SocketAddr::new(ip, port)],
        None => {
            let domain = url.host_str().ok_or(UrlError::Invalid)?.to_owned();
            tokio::task::spawn_blocking(move || {
                (domain.as_str(), port)
                    .to_socket_addrs()
                    .map(Iterator::collect)
                    .unwrap_or_default()
            })
            .await
            .unwrap_or_default()
        }
    };

    if addresses.is_empty() {
        return Err(UrlError::NotFound);
    }
    if !addresses.iter().all(|address| is_public(address.ip())) {
        return Err(UrlError::Private);
    }

    Ok(addresses)
}

pub async fn assert_public(url: &str) -> Result<(), UrlError> {
    public_addresses(&parse(url)?).await.map(|_| ())
}

pub async fn get(url: &str, timeout_seconds: i64, max_bytes: u64) -> Result<Fetched, UrlError> {
    let mut url = parse(url)?;

    for redirects in 0.. {
        let addresses = public_addresses(&url).await?;
        let mut request = client::get(url.as_str())
            .header("accept-encoding", "identity")
            .timeout(timeout_seconds.seconds());
        if literal_ip(&url).is_none()
            && let Some(domain) = url.host_str().map(str::to_owned)
        {
            request = request.configure_transport(move |transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .resolve_to_addrs(&domain, &addresses)
            });
        } else {
            request = request.configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()));
        }

        let response = request.stream().await.map_err(|_| UrlError::Unreachable)?;

        if response.redirect() {
            if redirects == MAX_REDIRECTS {
                return Err(UrlError::TooManyRedirects);
            }
            let location = response.header("location").ok_or(UrlError::Invalid)?;
            url = parse(url.join(location).map_err(|_| UrlError::Invalid)?.as_str())?;
            continue;
        }
        if !response.successful() {
            return Err(UrlError::Status(response.status().as_u16()));
        }

        let too_large = UrlError::TooLarge(max_bytes / (1024 * 1024));
        if response
            .header("content-length")
            .and_then(|length| length.parse::<u64>().ok())
            .is_some_and(|length| length > max_bytes)
        {
            return Err(too_large);
        }

        let mut bytes = Vec::new();
        let mut chunks = response.chunks();
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|_| UrlError::Unreachable)?;
            if (bytes.len() + chunk.len()) as u64 > max_bytes {
                return Err(too_large);
            }
            bytes.extend_from_slice(&chunk);
        }

        return Ok(Fetched {
            url: url.to_string(),
            bytes,
        });
    }

    Err(UrlError::TooManyRedirects)
}

pub async fn pinned_post(url: &str) -> Result<client::PendingRequest, UrlError> {
    let url = parse(url)?;
    let addresses = public_addresses(&url).await?;
    let domain = literal_ip(&url)
        .is_none()
        .then(|| url.host_str().map(str::to_owned))
        .flatten();

    Ok(client::post(url.as_str()).configure_transport(move |transport| {
        let transport = transport.redirect(reqwest::redirect::Policy::none());
        match &domain {
            Some(domain) => transport.resolve_to_addrs(domain, &addresses),
            None => transport,
        }
    }))
}

pub async fn post_json(url: &str, body: &serde_json::Value, timeout_seconds: i64) -> Result<(), UrlError> {
    let response = pinned_post(url)
        .await?
        .json(body)
        .timeout(timeout_seconds.seconds())
        .send()
        .await
        .map_err(|_| UrlError::Unreachable)?;

    if response.successful() {
        Ok(())
    } else {
        Err(UrlError::Status(response.status().as_u16()))
    }
}
