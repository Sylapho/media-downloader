use super::*;
use crate::{
    dependencies::{DependencyError, ExecutableResolver, Tool},
    extractor::{ExtractionErrorCode, YtDlpExtractor},
    process::{ProcessError, ProcessOutput, ProcessRequest, ProcessRunner},
};

pub(crate) struct PublicDns;
impl DnsResolver for PublicDns {
    async fn lookup(&self, _: &str, _: u16) -> Result<Vec<IpAddr>, ()> {
        Ok(vec![
            "8.8.8.8".parse().unwrap(),
            "2606:4700:4700::1111".parse().unwrap(),
        ])
    }
}

#[test]
fn initial_url_policy_rejects_local_protocols_names_and_nonpublic_ranges() {
    for input in [
        "file:///C:/secret",
        "javascript:alert(1)",
        "data:text/html,evil",
        "ftp://media.example.org/file",
        "https://user:secret@youtube.com/watch",
        "http://localhost/",
        "https://localhost.localdomain/",
        "https://service.local/",
        "https://metadata.google.internal/",
        "https://printer.lan/",
        "http://router.home.arpa/",
        "http://intranet/",
        "http://127.1/",
        "http://0x7f000001/",
        "http://2130706433/",
        "http://100.64.0.1/",
        "http://169.254.169.254/latest/",
        "http://198.18.0.1/",
        "http://192.0.2.1/",
        "http://198.51.100.1/",
        "http://203.0.113.1/",
        "http://240.0.0.1/",
        "http://[::ffff:192.168.1.1]/",
        "http://[::1]/",
        "https://[fc00::1]/",
        "https://[fe80::1]/",
        "http://[64:ff9b::7f00:1]/",
        "https://[2001:db8::1]/",
        "https://[2002:7f00:1::]/",
        "https://[3fff::1]/",
    ] {
        assert!(media_url(input).is_none(), "{input}");
    }
}

#[test]
fn public_media_urls_are_not_restricted_to_thumbnail_hosts_or_https_only() {
    for input in [
        "https://www.youtube.com/watch?v=jNQXAC9IVRw&feature=share",
        "https://youtu.be/jNQXAC9IVRw",
        "https://vimeo.com/123456",
        "http://media.example.org/movie",
        "https://media.example.org:8443/movie",
        "https://8.8.8.8/movie",
        "https://[2606:4700:4700::1111]/movie",
        "https://192.0.0.9/movie",
    ] {
        assert!(media_url(input).is_some(), "{input}");
    }
}

#[test]
fn thumbnails_require_an_exact_approved_https_origin() {
    for input in [
        "https://i.ytimg.com/vi/jNQXAC9IVRw/hqdefault.jpg",
        "https://i.vimeocdn.com/video/123_640.jpg",
        "https://I.YTIMG.COM:443/cover.jpg",
    ] {
        assert!(thumbnail_url(input).is_some(), "{input}");
    }
    for input in [
        "http://i.ytimg.com/cover.jpg",
        "https://i.ytimg.com.evil.example/cover.jpg",
        "https://evil.example/i.ytimg.com",
        "https://i.ytimg.com:8443/cover.jpg",
        "https://user:secret@i.ytimg.com/cover.jpg",
        "https://127.0.0.1/secret",
        "https://192.168.1.1/secret",
        "https://localhost/secret",
        "file:///secret",
        "javascript:alert(1)",
        "data:image/svg+xml,evil",
        "blob:https://i.ytimg.com/evil",
        "https:\\i.ytimg.com/cover.jpg",
        "https://i.ytimg.com/\ncover.jpg",
    ] {
        assert!(thumbnail_url(input).is_none(), "{input}");
    }
}

struct NeverResolver;
impl ExecutableResolver for NeverResolver {
    fn resolve(&self, _: Tool) -> Result<std::path::PathBuf, DependencyError> {
        panic!("blocked DNS must not resolve executables");
    }
}
struct NeverRunner;
impl ProcessRunner for NeverRunner {
    async fn run(&self, _: ProcessRequest) -> Result<ProcessOutput, ProcessError> {
        panic!("blocked DNS must not execute tools");
    }
}
struct Dns(Vec<IpAddr>);
impl DnsResolver for Dns {
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, ()> {
        assert_eq!(host, "media.example.org");
        assert_eq!(port, 443);
        Ok(self.0.clone())
    }
}

#[tokio::test]
async fn private_and_mixed_dns_answers_are_rejected_before_any_process() {
    for addresses in [
        vec!["10.1.2.3"],
        vec!["8.8.8.8", "127.0.0.1"],
        vec!["2606:4700:4700::1111", "fd00::1"],
        vec!["100.64.0.1"],
        vec!["169.254.169.254"],
    ] {
        let dns = Dns(addresses
            .into_iter()
            .map(|ip| ip.parse().unwrap())
            .collect());
        let error = YtDlpExtractor::new(&NeverRunner, &NeverResolver)
            .with_dns(&dns)
            .extract("https://media.example.org/watch?token=secret")
            .await
            .unwrap_err();
        assert_eq!(error.code, ExtractionErrorCode::InvalidUrl);
        assert!(!error.message.contains("secret"));
        assert!(!error.message.contains("10.1.2.3"));
    }
}

#[tokio::test]
async fn empty_failed_and_timed_out_dns_are_actionable_and_never_run_tools() {
    struct FailedDns;
    impl DnsResolver for FailedDns {
        async fn lookup(&self, _: &str, _: u16) -> Result<Vec<IpAddr>, ()> {
            Err(())
        }
    }
    let extractor = YtDlpExtractor::new(&NeverRunner, &NeverResolver);
    for error in [
        extractor
            .with_dns(&Dns(vec![]))
            .extract("https://media.example.org/watch")
            .await
            .unwrap_err(),
        YtDlpExtractor::new(&NeverRunner, &NeverResolver)
            .with_dns(&FailedDns)
            .extract("https://media.example.org/watch")
            .await
            .unwrap_err(),
    ] {
        assert_eq!(error.code, ExtractionErrorCode::NetworkError);
    }
    struct SlowDns;
    impl DnsResolver for SlowDns {
        async fn lookup(&self, _: &str, _: u16) -> Result<Vec<IpAddr>, ()> {
            std::future::pending().await
        }
    }
    let error = YtDlpExtractor::new(&NeverRunner, &NeverResolver)
        .with_dns(&SlowDns)
        .extract("https://media.example.org/watch")
        .await
        .unwrap_err();
    assert_eq!(error.code, ExtractionErrorCode::NetworkError);
    assert!(error.message.contains("timed out"));
}

#[test]
fn changing_a_public_url_to_a_private_host_or_local_protocol_is_revalidated() {
    let mut url = media_url("https://www.youtube.com/watch?v=fixture").unwrap();
    url.set_host(Some("127.0.0.1")).unwrap();
    assert!(media_url(url.as_str()).is_none());
    url.set_host(Some("www.youtube.com")).unwrap();
    url.set_scheme("ftp").unwrap();
    assert!(media_url(url.as_str()).is_none());
    // This tests the policy, not yt-dlp redirect enforcement (documented residual).
}
