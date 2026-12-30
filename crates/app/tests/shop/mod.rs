//! The computer of a user, and the place that new versions come from.

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use minisign::KeyPair;
use owo_git_domain::release::{own, package};
use serde_json::{Value, json};
use tempfile::TempDir;

const PROGRAM: &str = if cfg!(windows) {
    "owo-git-agent.exe"
} else {
    "owo-git-agent"
};

/// As long as the real one, because it takes its place in the program.
pub fn later() -> String {
    format!("9{}", &own()[1..])
}

type Files = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

pub struct World {
    pub folder: TempDir,
    port: u16,
    keys: KeyPair,
    files: Files,
    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    asked: Arc<Mutex<Vec<String>>>,
    shop: String,
    pub service: Option<Child>,
}

/// Answers `GET` with files. Whoever asks gets one answer per connection.
fn serve(files: Files, asked: Arc<Mutex<Vec<String>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for connection in listener.incoming() {
            let mut connection = connection.unwrap();
            let mut lines = BufReader::new(connection.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap_or_default();
            while lines
                .next()
                .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
            {}
            let path = first.split(' ').nth(1).unwrap_or_default().to_owned();
            let files = files.lock().unwrap();
            let found = files.iter().find(|(name, _)| *name == path);
            let (status, body) = found.map_or((404, &b"{}"[..]), |(_, body)| (200, body));
            let head = format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = connection.write_all(head.as_bytes());
            let _ = connection.write_all(body);
            asked.lock().unwrap().push(path);
        }
    });
    address
}

impl World {
    pub fn new() -> Self {
        let (files, asked) = (Files::default(), Arc::default());
        let port = TcpListener::bind("127.0.0.1:0").unwrap();
        World {
            folder: tempfile::tempdir().unwrap(),
            port: port.local_addr().unwrap().port(),
            keys: KeyPair::generate_unencrypted_keypair(Default::default()).unwrap(),
            shop: serve(Arc::clone(&files), Arc::clone(&asked)),
            files,
            asked,
            service: None,
        }
    }

    pub fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        let home = self.at("home");
        command
            .env("HOME", &home)
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("OWO_GIT_AGENT_HOME", self.at("agent"))
            .env("OWO_GIT_AGENT_PORT", self.port.to_string())
            .env("OWO_GIT_AGENT_GITHUB_API", &self.shop)
            .env("OWO_GIT_AGENT_UPDATE_KEY", self.keys.pk.to_base64())
            .env("OWO_GIT_AGENT_HURRY", "1")
            .env("FAKE_WINDOW", self.at("window"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    pub fn installed(&self) -> PathBuf {
        if cfg!(windows) {
            let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
            return folder.join("Programs/OwO! Git Agent").join(PROGRAM);
        }
        self.at("home/.local/bin").join(PROGRAM)
    }

    /// A folder like the ones people download. On Linux, a script stands in
    /// for the window and writes down how it is called.
    pub fn download(&self, name: &str, program: &[u8]) -> PathBuf {
        let folder = self.at(name);
        std::fs::create_dir_all(&folder).unwrap();
        write_program(&folder.join(PROGRAM), program);
        #[cfg(windows)]
        std::fs::copy(
            env!("CARGO_BIN_EXE_owo-git-agent-start"),
            folder.join("owo-git-agent-start.exe"),
        )
        .unwrap();
        if let Some(shell) = std::env::var_os("OWO_TEST_SHELL") {
            // The real one, for example in CI on Windows.
            copy_folder(Path::new(&shell), &folder.join("window"));
        } else if cfg!(unix) {
            let script = format!(
                "#!/bin/sh\n# {name}\necho \"$*\" >> \"$FAKE_WINDOW.log\"\n\
                 case \"$*\" in *--leave*) rm \"$FAKE_WINDOW\" 2> /dev/null && exit 3; exit 0;; esac\n\
                 touch \"$FAKE_WINDOW\"\n"
            );
            std::fs::create_dir_all(folder.join("window")).unwrap();
            write_program(
                &folder.join("window/owo-git-agent-window"),
                script.as_bytes(),
            );
        }
        folder
    }

    pub fn install(&self, folder: &Path) {
        let (done, said) = self.try_install(folder, &[], "agent");
        assert!(done, "{said}");
    }

    /// Whether it worked, and what it said. `home` is the folder with the
    /// settings of whoever installs.
    pub fn try_install(&self, folder: &Path, options: &[&str], home: &str) -> (bool, String) {
        let mut command = self.command(&folder.join(PROGRAM));
        command.arg("install").args(options);
        if folder.join("window").exists() {
            command.arg("--shell").arg(folder.join("window"));
        }
        self.listen(command, home)
    }

    /// With the installed program, as the README says.
    pub fn try_uninstall(&self, options: &[&str]) -> (bool, String) {
        let mut command = self.command(&self.installed());
        command.arg("uninstall").args(options);
        self.listen(command, "agent")
    }

    fn listen(&self, mut command: Command, home: &str) -> (bool, String) {
        // Not a pipe: on Windows, the service that is started again would keep
        // it open, and reading it would never end.
        let words = self.at("words");
        let file = std::fs::File::create(&words).unwrap();
        command
            .env("OWO_GIT_AGENT_HOME", self.at(home))
            .stdout(file.try_clone().unwrap())
            .stderr(file);
        let status = start(&mut command).wait().unwrap();
        let said = std::fs::read_to_string(words).unwrap();
        (status.success(), said)
    }

    /// As the page in the desktop window tells it with every request.
    pub async fn say_unsaved(&self, unsaved: &str) {
        let token = std::fs::read_to_string(self.at("agent/token")).unwrap();
        let url = format!("http://127.0.0.1:{}/api/v1/update", self.port);
        let request = reqwest::Client::new().get(url).bearer_auth(token);
        let answer = request.header("x-owo-unsaved", unsaved).send().await;
        assert!(answer.unwrap().status().is_success());
    }

    /// Offers this program as the version `later`.
    pub fn release(&self, program: &[u8]) {
        let tag = format!("v{}", later());
        let package = package(&tag, std::env::consts::OS, std::env::consts::ARCH).unwrap();
        self.download(&package, program);
        let ending = if cfg!(windows) { "zip" } else { "tar.gz" };
        let archive = format!("{package}.{ending}");
        let packed = Command::new("tar")
            .current_dir(self.folder.path())
            .args(["-a", "-c", "-f", &archive, &package])
            .status();
        assert!(packed.unwrap().success());
        let content = std::fs::read(self.at(&archive)).unwrap();
        let about = format!("timestamp:1\tfile:{archive}\thashed");
        let signature = minisign::sign(
            Some(&self.keys.pk),
            &self.keys.sk,
            content.as_slice(),
            Some(&about),
            None,
        );
        let asset = |name: &str, size: usize| {
            let url = format!("{}/{name}", self.shop);
            json!({ "name": name, "size": size, "browser_download_url": url })
        };
        let signed = format!("{archive}.minisig");
        let answer = json!({
            "tag_name": tag,
            "body": "Better",
            "assets": [asset(&archive, content.len()), asset(&signed, 0)],
        });
        *self.files.lock().unwrap() = vec![
            (
                "/repos/OwOTeam/OwO-Git-Agent/releases/latest".into(),
                answer.to_string().into(),
            ),
            (format!("/{signed}"), signature.unwrap().to_string().into()),
            (format!("/{archive}"), content),
        ];
    }

    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    pub fn downloads(&self) -> usize {
        let asked = self.asked.lock().unwrap();
        let archives = asked.iter().filter(|path| path.contains("-v9"));
        archives.filter(|path| !path.ends_with(".minisig")).count()
    }

    pub async fn start(&mut self) {
        let mut command = self.command(&self.installed());
        self.service = Some(start(command.arg("serve")));
        self.wait("the service", async || self.version().await.is_some())
            .await;
    }

    pub async fn version(&self) -> Option<String> {
        let url = format!("http://127.0.0.1:{}/api/v1/health", self.port);
        let answer: Value = reqwest::get(url).await.ok()?.json().await.ok()?;
        Some(answer["version"].as_str()?.to_owned())
    }

    /// As a page that somebody looks at, if `visible`.
    pub async fn call(&self, method: &str, path: &str, body: Value, visible: bool) -> Value {
        let token = std::fs::read_to_string(self.at("agent/token")).unwrap();
        let url = format!("http://127.0.0.1:{}/api/v1{path}", self.port);
        let mut request = reqwest::Client::new()
            .request(method.parse().unwrap(), url)
            .bearer_auth(token);
        if visible {
            request = request.header("x-owo-visible", "1");
        }
        if method != "GET" {
            request = request.json(&body);
        }
        let Ok(response) = request.send().await else {
            return Value::Null;
        };
        response.json().await.unwrap_or_default()
    }

    pub async fn state(&self, visible: bool) -> Value {
        self.call("GET", "/update", Value::Null, visible).await
    }

    pub async fn wait(&self, what: &str, is_so: impl AsyncFn() -> bool) {
        let started = Instant::now();
        while !is_so().await {
            assert!(started.elapsed() < Duration::from_secs(90), "{what}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    pub fn window_log(&self) -> String {
        std::fs::read_to_string(self.at("window.log")).unwrap_or_default()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        if let Some(service) = &mut self.service {
            let _ = service.kill();
            let _ = service.wait();
        }
        // One that an installation has started is nobody's child here.
        if let Ok(token) = std::fs::read_to_string(self.at("agent/token"))
            && let Ok(mut service) = std::net::TcpStream::connect(("127.0.0.1", self.port))
        {
            let _ = write!(
                service,
                "POST /api/v1/quit HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {token}\r\n\
                 content-length: 0\r\nconnection: close\r\n\r\n",
                self.port
            );
            let _ = std::io::copy(&mut service, &mut std::io::sink());
        }
        if cfg!(windows) {
            let _ = Command::new("taskkill")
                .args(["/F", "/IM", PROGRAM])
                .status();
            let _ = self.command(&self.installed()).arg("uninstall").status();
        }
    }
}

/// Another test can start a program just while this one writes the file. For a
/// moment, the new process has it open too, and Linux calls it busy.
fn start(command: &mut Command) -> Child {
    loop {
        match command.spawn() {
            Err(error) if error.kind() == ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(20));
            }
            started => return started.unwrap(),
        }
    }
}

fn write_program(place: &Path, content: &[u8]) {
    std::fs::write(place, content).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(place, mode).unwrap();
    }
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The program that was just built, without what only a debugger needs.
pub fn built(folder: &Path) -> Vec<u8> {
    let program = Path::new(env!("CARGO_BIN_EXE_owo-git-agent"));
    let small = folder.join("small");
    let stripped = Command::new("strip")
        .arg("-o")
        .arg(&small)
        .arg(program)
        .status();
    let done = stripped.is_ok_and(|status| status.success());
    std::fs::read(if done { &small } else { program }).unwrap()
}

/// Turns the program into a later version by changing the text of its version.
pub fn made_later(program: &[u8]) -> Vec<u8> {
    let mark = format!("owo-git-agent-version:{}", own());
    let other = format!("owo-git-agent-version:{}", later());
    let mut changed = program.to_vec();
    let mut found = 0;
    let first = mark.as_bytes()[0];
    for (at, _) in program
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == first)
    {
        if program[at..].starts_with(mark.as_bytes()) {
            changed[at..at + mark.len()].copy_from_slice(other.as_bytes());
            found += 1;
        }
    }
    assert!(found > 0, "the version is not in one piece in the program");
    changed
}

/// On Windows, both tests change what is installed for the user.
pub static ALONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn may_install() -> bool {
    cfg!(unix) || std::env::var_os("OWO_TEST_MAY_INSTALL").is_some()
}
