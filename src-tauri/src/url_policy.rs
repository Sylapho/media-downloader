use std::{future::Future, net::IpAddr};
use url::{Host, Url};

pub(crate) trait DnsResolver: Sync {
    fn lookup(&self, host: &str, port: u16)
        -> impl Future<Output = Result<Vec<IpAddr>, ()>> + Send;
}

pub(crate) struct SystemDns;
impl DnsResolver for SystemDns {
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, ()> {
        tokio::net::lookup_host((host, port))
            .await
            .map(|addresses| addresses.map(|address| address.ip()).collect())
            .map_err(|_| ())
    }
}

/// Initial-destination screening, not a sandbox for yt-dlp's later requests.
pub(crate) fn media_url(input: &str) -> Option<Url> {
    if input.len() > 4096 || input.chars().any(char::is_control) {
        return None;
    }
    let input = input.trim();
    let (scheme, authority) = input.split_once("://")?;
    if input.chars().any(char::is_whitespace)
        || input.contains('\\')
        || !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        || authority.starts_with('/')
        || authority.is_empty()
    {
        return None;
    }
    let url = Url::parse(input).ok()?;
    if !url.username().is_empty() || url.password().is_some() || url.port() == Some(0) {
        return None;
    }
    match url.host()? {
        Host::Domain(host) if !public_hostname(host) => None,
        Host::Ipv4(ip) if !public_ip(IpAddr::V4(ip)) => None,
        Host::Ipv6(ip) if !public_ip(IpAddr::V6(ip)) => None,
        _ => Some(url),
    }
}

fn public_hostname(host: &str) -> bool {
    let host = host.trim_end_matches('.');
    host.contains('.')
        && ![
            "localhost",
            "localhost.localdomain",
            "local",
            "internal",
            "lan",
            "home",
            "home.arpa",
        ]
        .iter()
        .any(|suffix| host == *suffix || host.ends_with(&format!(".{suffix}")))
}

pub(crate) fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(matches!(a, 0 | 10 | 127 | 224..=255)
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 168)
                || (a == 192 && b == 0 && c == 0 && !matches!(ip.octets()[3], 9 | 10))
                || (a == 192 && b == 0 && c == 2)
                || (a == 192 && b == 88 && c == 99)
                || (a == 198 && matches!(b, 18 | 19))
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return public_ip(IpAddr::V4(mapped));
            }
            let s = ip.segments();
            // Globally routed unicast; exclude documented transition/special ranges.
            (0x2000..=0x3fff).contains(&s[0])
                && !(s[0] == 0x2001
                    && (s[1] == 0
                        || s[1] == 0xdb8
                        || (s[1] == 2 && s[2] == 0)
                        || (0x10..=0x2f).contains(&s[1])))
                && s[0] != 0x2002
                && !(s[0] == 0x3fff && s[1] <= 0x0fff)
        }
    }
}

pub(crate) fn thumbnail_url(input: &str) -> Option<String> {
    let url = media_url(input)?;
    if url.scheme() != "https" || url.port_or_known_default() != Some(443) {
        return None;
    }
    let policy: serde_json::Value =
        serde_json::from_str(include_str!("../../security-policy.json"))
            .expect("valid embedded thumbnail policy");
    policy["thumbnailOrigins"]
        .as_array()?
        .iter()
        .any(|origin| origin.as_str() == Some(url.origin().ascii_serialization().as_str()))
        .then(|| url.to_string())
}

#[cfg(test)]
pub(crate) mod tests;
