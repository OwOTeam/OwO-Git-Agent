//! The interface is embedded from `web/dist`. Without a web build the program
//! still compiles and shows a page that says what to run.

use std::path::Path;

fn main() {
    let dist = Path::new("../../web/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let index = dist.join("index.html");
    if !index.exists() {
        let page = "<!doctype html><meta charset=utf-8><title>OwO! Git Agent</title>\
            <p>The interface is not built yet. Run <code>npm --prefix web run build</code> and build again.";
        let written = std::fs::create_dir_all(dist).and_then(|()| std::fs::write(index, page));
        if let Err(error) = written {
            println!("cargo:warning=could not create web/dist: {error}");
        }
    }
}
