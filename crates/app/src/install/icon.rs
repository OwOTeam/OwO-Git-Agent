//! The program icon in the formats of macOS and Windows. Both are containers
//! that may simply hold a PNG picture.

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const PNG_512: &[u8] = include_bytes!("../../assets/icon-512.png");
#[cfg_attr(not(windows), allow(dead_code))]
pub const PNG_256: &[u8] = include_bytes!("../../assets/icon-256.png");
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const SVG: &str = include_str!("../../../../web/public/icon.svg");

/// An `.icns` file with one picture of 512 pixels (`ic09`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn icns(png: &[u8]) -> Vec<u8> {
    let entry = png.len() as u32 + 8;
    let mut file = b"icns".to_vec();
    file.extend((entry + 8).to_be_bytes());
    file.extend(b"ic09");
    file.extend(entry.to_be_bytes());
    file.extend(png);
    file
}

/// An `.ico` file with one picture of 256 pixels, which is written as 0.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn ico(png: &[u8]) -> Vec<u8> {
    const HEADER: u32 = 6 + 16;
    let mut file = vec![0, 0, 1, 0, 1, 0]; // reserved, type icon, one picture
    file.extend([0, 0, 0, 0, 1, 0, 32, 0]); // size, colours, planes, bits
    file.extend((png.len() as u32).to_le_bytes());
    file.extend(HEADER.to_le_bytes());
    file.extend(png);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_containers_state_their_length() {
        let icns = icns(PNG_512);
        assert_eq!(&icns[..4], b"icns");
        assert_eq!(icns[4..8], (icns.len() as u32).to_be_bytes());
        assert_eq!(&icns[16..20], b"\x89PNG");
        let ico = ico(PNG_256);
        assert_eq!(ico.len(), PNG_256.len() + 22);
        assert_eq!(&ico[22..26], b"\x89PNG");
    }
}
