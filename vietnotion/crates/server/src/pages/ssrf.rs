//! Chặn truy cập mạng nội bộ khi máy chủ tự đi lấy nội dung từ một địa chỉ do người dùng dán.
//!
//! Quy tắc: địa chỉ phải là http/https, tên miền phải phân giải ra **toàn bộ** địa chỉ công khai,
//! và mỗi bước chuyển hướng được kiểm lại từ đầu. Kiểm trước khi gửi, không kiểm sau khi gửi.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use axum::async_trait;
use url::{Host, Url};

#[derive(Debug, PartialEq, Eq)]
pub enum Blocked {
    /// Chỉ http và https được đi lấy nội dung (chặn file://, gopher://, data: ...).
    Scheme(String),
    MissingHost,
    /// Địa chỉ thuộc dải nội bộ, máy cục bộ hoặc dịch vụ siêu dữ liệu.
    PrivateAddress(IpAddr),
    /// Không phân giải được tên miền.
    Unresolvable(String),
}

impl Blocked {
    pub fn reason(&self) -> String {
        match self {
            Self::Scheme(scheme) => format!("Giao thức {scheme} không được đi lấy nội dung"),
            Self::MissingHost => "Địa chỉ thiếu tên miền".into(),
            Self::PrivateAddress(ip) => {
                format!("Địa chỉ {ip} thuộc mạng nội bộ nên bị từ chối trước khi gửi yêu cầu")
            }
            Self::Unresolvable(host) => format!("Không phân giải được tên miền {host}"),
        }
    }
}

/// Dải địa chỉ IPv4 không được phép đi tới: máy cục bộ, mạng riêng, link-local (kể cả
/// 169.254.169.254 của dịch vụ siêu dữ liệu), CGNAT, tài liệu, đo kiểm, multicast và dải dành
/// riêng.
pub fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let blocked = match (a, b) {
        (0, _) | (10, _) | (127, _) => true,
        (100, 64..=127) => true,
        (169, 254) => true,
        (172, 16..=31) => true,
        (192, 168) => true,
        (198, 18 | 19) => true,
        (192, 0) => c == 0 || c == 2,
        (192, 88) => c == 99,
        (198, 51) => c == 100,
        (203, 0) => c == 113,
        (224..=255, _) => true,
        _ => false,
    };
    !blocked
}

pub fn is_public_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_public_v4(mapped);
    }
    let segments = ip.segments();
    // NAT64 (64:ff9b::/96) bọc một địa chỉ IPv4 bên trong.
    if segments[0] == 0x0064 && segments[1] == 0xff9b && segments[2..6] == [0, 0, 0, 0] {
        let embedded = Ipv4Addr::new(
            (segments[6] >> 8) as u8,
            (segments[6] & 0xff) as u8,
            (segments[7] >> 8) as u8,
            (segments[7] & 0xff) as u8,
        );
        return is_public_v4(embedded);
    }
    let blocked = ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // fc00::/7 unique local, fe80::/10 link-local, 2001:db8::/32 tài liệu.
        || segments[0] & 0xfe00 == 0xfc00
        || segments[0] & 0xffc0 == 0xfe80
        || (segments[0] == 0x2001 && segments[1] == 0x0db8);
    !blocked
}

pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

/// Kiểm phần tĩnh của địa chỉ: giao thức, có tên miền, và nếu tên miền là một địa chỉ IP viết
/// thẳng thì địa chỉ đó phải công khai.
pub fn check_url(raw: &str) -> Result<Url, Blocked> {
    let url = Url::parse(raw).map_err(|_| Blocked::MissingHost)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(Blocked::Scheme(url.scheme().to_string()));
    }
    match url.host() {
        None => Err(Blocked::MissingHost),
        Some(Host::Ipv4(ip)) if !is_public_v4(ip) => Err(Blocked::PrivateAddress(ip.into())),
        Some(Host::Ipv6(ip)) if !is_public_v6(ip) => Err(Blocked::PrivateAddress(ip.into())),
        Some(_) => Ok(url),
    }
}

/// Phân giải tên miền. Tách thành một đặc tả riêng để bài kiểm diễn lại được cảnh "tên miền
/// công khai trỏ vào mạng nội bộ" mà không phụ thuộc vào máy chủ tên miền thật.
#[async_trait]
pub trait Resolver: Send + Sync {
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, String>;
}

/// Bản mặc định: hỏi hệ điều hành.
pub struct SystemResolver;

#[async_trait]
impl Resolver for SystemResolver {
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
        tokio::net::lookup_host((host, port))
            .await
            .map(|addresses| addresses.collect())
            .map_err(|error| error.to_string())
    }
}

/// Phân giải tên miền rồi từ chối nếu **bất kỳ** địa chỉ nào thuộc dải nội bộ, nên một tên miền
/// công khai trỏ vào mạng nội bộ bị chặn trước khi có yêu cầu nào được gửi.
pub async fn resolve(resolver: &dyn Resolver, url: &Url) -> Result<SocketAddr, Blocked> {
    let host = url.host_str().ok_or(Blocked::MissingHost)?.to_string();
    let port = url
        .port_or_known_default()
        .ok_or(Blocked::Scheme(url.scheme().to_string()))?;
    let addresses = resolver
        .lookup(&host, port)
        .await
        .map_err(|_| Blocked::Unresolvable(host.clone()))?;
    if let Some(private) = addresses.iter().find(|addr| !is_public(addr.ip())) {
        return Err(Blocked::PrivateAddress(private.ip()));
    }
    addresses
        .into_iter()
        .next()
        .ok_or(Blocked::Unresolvable(host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_and_metadata_ranges_are_never_public() {
        for blocked in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.100.200",
            "0.0.0.0",
            "198.18.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fd00:ec2::254",
            "fe80::1",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
        ] {
            let ip: IpAddr = blocked.parse().unwrap();
            assert!(!is_public(ip), "{blocked}");
        }
        for allowed in ["8.8.8.8", "1.1.1.1", "93.184.216.34", "2606:4700::1111"] {
            let ip: IpAddr = allowed.parse().unwrap();
            assert!(is_public(ip), "{allowed}");
        }
    }

    #[test]
    fn only_http_schemes_with_a_public_host_pass_the_static_check() {
        assert!(check_url("https://example.com/a").is_ok());
        assert!(matches!(
            check_url("file:///etc/passwd"),
            Err(Blocked::Scheme(_))
        ));
        assert!(matches!(
            check_url("http://169.254.169.254/latest/meta-data/"),
            Err(Blocked::PrivateAddress(_))
        ));
        assert!(matches!(
            check_url("http://[::1]:8080/"),
            Err(Blocked::PrivateAddress(_))
        ));
    }

    /// Những cách viết vòng vo của cùng một địa chỉ nội bộ phải bị chặn *vì là địa chỉ nội bộ*,
    /// chứ không phải tình cờ vì phân tích địa chỉ thất bại.
    #[test]
    fn roundabout_spellings_of_a_private_address_are_still_recognised_as_private() {
        for (raw, expected) in [
            ("http://2130706433/", "127.0.0.1"),
            ("http://0177.0.0.1/", "127.0.0.1"),
            ("http://0x7f.1/", "127.0.0.1"),
            ("http://[::ffff:169.254.169.254]/", "::ffff:169.254.169.254"),
            ("http://[::ffff:a00:1]/", "::ffff:10.0.0.1"),
            ("http://[64:ff9b::a9fe:a9fe]/", "64:ff9b::a9fe:a9fe"),
            ("http://[0:0:0:0:0:0:0:1]/", "::1"),
        ] {
            match check_url(raw) {
                Err(Blocked::PrivateAddress(ip)) => {
                    assert_eq!(ip.to_string(), expected, "{raw}")
                }
                other => panic!("{raw} phải bị chặn vì là địa chỉ nội bộ, nhận {other:?}"),
            }
        }
    }
}
