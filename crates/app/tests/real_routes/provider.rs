use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub struct Provider(Child);

impl Drop for Provider {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn server(home: &Path, project: &Path) -> (Provider, String) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real_routes/model.py");
    let mut child = Provider(
        Command::new("python3")
            .arg(&source)
            .arg(project)
            .env_remove("ANTHROPIC_BASE_URL")
            .current_dir(home)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut address = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut address)
        .unwrap();
    let url = address.trim();
    assert!(url.starts_with("http://127.0.0.1:"));
    fs::write(home.join("endpoint"), url).unwrap();
    (child, url.to_owned())
}
