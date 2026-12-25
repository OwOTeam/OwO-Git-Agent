//! Pictures from the internet that a document mentions. The document may be
//! anybody's, so its addresses must not lead into the network of the user, and
//! what comes back has to be a picture.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Whether an address belongs to the internet, and not to this computer or
/// the network around it.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

/// `198.18.0.0/15` counts as public: programs that lead all traffic through a
/// proxy give every name an address from there.
fn is_public_v4(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    // Shared by the customers of a provider, and by some private networks.
    let shared = first == 100 && (64..128).contains(&second);
    !(first == 0
        || first >= 240
        || shared
        || address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_multicast())
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let parts = address.segments();
    // An address of the older kind can be packed into one of the newer kind.
    let packed = Ipv4Addr::from((u32::from(parts[6]) << 16) | u32::from(parts[7]));
    if let Some(older) = address.to_ipv4_mapped() {
        return is_public_v4(older);
    }
    if parts[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_public_v4(packed);
    }
    // Everything the internet uses begins with 2 or 3.
    parts[0] & 0xe000 == 0x2000
}

/// Names that mean something only in the network of the user, whoever resolves
/// them: a proxy may know more of them than this computer.
pub fn is_local_name(name: &str) -> bool {
    let name = name.trim_end_matches('.');
    let Some((_, last)) = name.rsplit_once('.') else {
        return true;
    };
    let last = last.to_ascii_lowercase();
    let local = [
        "local",
        "localhost",
        "internal",
        "lan",
        "home",
        "corp",
        "intranet",
        "arpa",
    ];
    local.contains(&last.as_str())
}

/// The kind of a picture by its content. What the server says about it does
/// not count. `None` if it is something else.
pub fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    let brand = bytes.get(4..12).unwrap_or_default();
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [0, 0, 1, 0, ..] => Some("image/x-icon"),
        _ if brand == b"ftypavif" || brand == b"ftypavis" => Some("image/avif"),
        _ if is_svg(bytes) => Some("image/svg+xml"),
        _ => None,
    }
}

/// The first element has to be the drawing. A page that contains one is none.
fn is_svg(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let end = if rest.starts_with("<?") {
            "?>"
        } else if rest.starts_with("<!--") {
            "-->"
        } else if rest.starts_with("<!DOCTYPE svg") {
            ">"
        } else {
            return rest.starts_with("<svg");
        };
        let Some((_, after)) = rest.split_once(end) else {
            return false;
        };
        rest = after.trim_start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet_is_public() {
        for address in [
            "1.1.1.1",
            "185.199.108.133",
            "198.18.0.7",
            "2606:4700::1",
            "64:ff9b::101:101",
        ] {
            assert!(is_public(address.parse().unwrap()), "{address}");
        }
        for address in [
            "0.0.0.0",
            "10.1.2.3",
            "100.100.1.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "64:ff9b::c0a8:101",
            "fd00::1",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!is_public(address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn names_of_the_own_network_are_local() {
        for name in [
            "router",
            "nas.local",
            "a.b.internal",
            "printer.LAN.",
            "x.home.arpa",
        ] {
            assert!(is_local_name(name), "{name}");
        }
        for name in ["example.com", "img.shields.io", "local.example.com"] {
            assert!(!is_local_name(name), "{name}");
        }
    }

    #[test]
    fn pictures_are_known_by_their_content() {
        for (bytes, kind) in [
            (&b"\x89PNG\r\n\x1a\n"[..], Some("image/png")),
            (b"RIFF\x01\x02\x03\x04WEBPVP8 ", Some("image/webp")),
            (b"\0\0\0\x20ftypavif", Some("image/avif")),
            (b"<svg xmlns=\"x\"/>", Some("image/svg+xml")),
            (
                b"\xef\xbb\xbf<?xml version=\"1.0\"?>\n<!-- x -->\n<!DOCTYPE svg PUBLIC \"x\">\n<svg/>",
                Some("image/svg+xml"),
            ),
            (b"<!DOCTYPE html><svg/>", None),
            (b"<html><svg/></html>", None),
            (b"<!-- never ends", None),
            (b"", None),
        ] {
            assert_eq!(kind_of(bytes), kind, "{bytes:?}");
        }
    }
}
