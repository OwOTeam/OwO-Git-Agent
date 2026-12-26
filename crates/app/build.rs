//! The interface is embedded from `web/dist`. Without a web build the program
//! still compiles and shows a page that says what to run. On Windows, the
//! programs also get their icon here.

use std::path::Path;

fn main() -> std::io::Result<()> {
    page();
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        icon()?;
    }
    Ok(())
}

fn page() {
    let dist = Path::new("../../web/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let index = dist.join("index.html");
    if !index.exists() {
        let page = "<!doctype html><meta charset=utf-8><title>OwO! Git Agent (Community)</title>\
            <p>The interface is not built yet. Run <code>npm --prefix web run build</code> and build again.";
        let written = std::fs::create_dir_all(dist).and_then(|()| std::fs::write(index, page));
        if let Err(error) = written {
            println!("cargo:warning=could not create web/dist: {error}");
        }
    }
}

/// Windows shows the picture that lies in the file of a program. The linker takes
/// it from a resource file, whose format is small enough to be written here.
fn icon() -> std::io::Result<()> {
    const ICON: u16 = 3;
    const LIST_OF_ICONS: u16 = 14;
    let picture = "assets/icon-256.png";
    println!("cargo:rerun-if-changed={picture}");
    let png = std::fs::read(picture)?;

    // One picture of 256 pixels, which is written as 0. The last number is its name.
    let mut list = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
    list.extend((png.len() as u32).to_le_bytes());
    list.extend(1_u16.to_le_bytes());

    // An empty one at the beginning says that this is the new format.
    let mut file = resource(0, 0, &[]);
    file.extend(resource(ICON, 1, &png));
    file.extend(resource(LIST_OF_ICONS, 1, &list));
    let folder = std::env::var_os("OUT_DIR").unwrap_or_default();
    let place = Path::new(&folder).join("icon.res");
    std::fs::write(&place, file)?;
    println!("cargo:rustc-link-arg-bins={}", place.display());
    Ok(())
}

fn resource(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    const HEAD: u32 = 32;
    /// In front of a number that stands for a name.
    const NUMBER: u16 = 0xffff;
    let mut all = Vec::new();
    all.extend((data.len() as u32).to_le_bytes());
    all.extend(HEAD.to_le_bytes());
    for word in [NUMBER, kind, NUMBER, name] {
        all.extend(word.to_le_bytes());
    }
    // Versions, language and others: nothing of it matters for a picture.
    all.resize(HEAD as usize, 0);
    all.extend(data);
    all.resize(all.len().next_multiple_of(4), 0);
    all
}
