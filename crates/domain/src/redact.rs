//! Keeps secrets out of text that is sent to a model.
//!
//! What a secret looks like is decided in `secrets`. This is a safety net, not
//! a guarantee. The interface says so where it asks for permission to use a
//! cloud model.

use crate::secrets::{Care, Hit, Scanner, care_for, is_private};

/// Files whose content is never sent. Some of them belong into a repository,
/// but often have a token in them all the same.
pub fn is_sensitive_path(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let more = [".npmrc", ".pypirc", ".envrc", "wp-config.php"];
    is_private(path) || more.contains(&name.to_lowercase().as_str())
}

/// Takes the addresses out of lines such as `Signed-off-by: Ann <ann@example.com>`.
/// Who did something can be told by the name alone.
pub fn without_addresses(message: &str) -> String {
    let mut text = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find('<') {
        let (before, tail) = rest.split_at(start);
        let inside = tail[1..].split(['>', '<', '\n', ' ']).next();
        let inside = inside.unwrap_or_default();
        let closed = tail[1 + inside.len()..].starts_with('>');
        if closed && inside.contains('@') {
            text.push_str(before.trim_end_matches(' '));
            rest = &tail[inside.len() + 2..];
        } else {
            text.push_str(before);
            text.push('<');
            rest = &tail[1..];
        }
    }
    text.push_str(rest);
    text
}

/// Replaced secrets, in the order of their placeholders.
#[derive(Debug, Default)]
pub struct Masked {
    secrets: Vec<String>,
}

impl Masked {
    /// Replaces secrets with numbered placeholders. Calling it again continues
    /// the numbering and reuses the placeholder of a secret seen before.
    ///
    /// The text can be a diff. Then its headers say what kind of file follows.
    /// Of other text, nothing is known, so it is looked at most closely.
    pub fn mask(&mut self, text: &str) -> String {
        self.mask_as(Care::Settings, text)
    }

    /// Text that comes from one file.
    pub fn mask_file(&mut self, path: &str, text: &str) -> String {
        self.mask_as(care_for(path), text)
    }

    fn mask_as(&mut self, care: Care, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut scanner = Scanner::for_models(care);
        let mut in_key = false;
        for line in text.split_inclusive('\n') {
            if let Some(path) = line.strip_prefix("+++ b/") {
                scanner = Scanner::for_models(care_for(path.trim_end()));
            }
            if line.contains("-----BEGIN ") && line.contains("PRIVATE KEY") {
                in_key = true;
            }
            if in_key {
                in_key = !line.contains("-----END ");
                let body = line.trim_end_matches(['\n', '\r']);
                result.push_str(&self.placeholder(body));
                result.push_str(&line[body.len()..]);
            } else {
                let hits = scanner.line(line.trim_end_matches(['\n', '\r']));
                self.replace(line, &hits, &mut result);
            }
        }
        result
    }

    /// Puts the secrets back into text the model wrote.
    pub fn restore(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (index, secret) in self.secrets.iter().enumerate() {
            text = text.replace(&name(index), secret);
        }
        text
    }

    pub fn is_empty(&self) -> bool {
        self.secrets.is_empty()
    }

    fn placeholder(&mut self, secret: &str) -> String {
        let index = match self.secrets.iter().position(|known| known == secret) {
            Some(index) => index,
            None => {
                self.secrets.push(secret.to_owned());
                self.secrets.len() - 1
            }
        };
        name(index)
    }

    fn replace(&mut self, line: &str, hits: &[Hit], result: &mut String) {
        let mut done = 0;
        for hit in hits {
            result.push_str(&line[done..hit.start]);
            result.push_str(&self.placeholder(&line[hit.start..hit.end]));
            done = hit.end;
        }
        result.push_str(&line[done..]);
    }
}

/// Stands for a secret where people read, whatever its length.
pub const DOTS: &str = "•••";

/// For showing something: nobody can bring the secrets back.
pub fn hidden(text: &str) -> String {
    let mut masked = Masked::default();
    let mut text = masked.mask(text);
    for index in 0..masked.secrets.len() {
        text = text.replace(&name(index), DOTS);
    }
    text
}

fn name(index: usize) -> String {
    format!("[[SECRET_{}]]", index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_and_addresses_go() {
        let message = "fix: a <b> in Vec<T>\n\nSigned-off-by: Ann Lee <ann@example.com>\nCo-authored-by: Bo<bo@x>";
        assert_eq!(
            without_addresses(message),
            "fix: a <b> in Vec<T>\n\nSigned-off-by: Ann Lee\nCo-authored-by: Bo"
        );
        assert_eq!(without_addresses("a < b @ c > d <"), "a < b @ c > d <");
        assert_eq!(without_addresses("<长@x> <é"), " <é");
    }

    #[test]
    fn knows_files_that_hold_secrets() {
        for path in [
            ".env",
            "deploy/.env.production",
            "a/server.KEY",
            "id_ed25519",
            "x/.npmrc",
        ] {
            assert!(is_sensitive_path(path), "{path}");
        }
        for path in [
            "src/main.rs",
            ".env.example",
            "docs/keys.md",
            "environment.ts",
        ] {
            assert!(!is_sensitive_path(path), "{path}");
        }
    }

    #[test]
    fn masks_and_restores() {
        let text = "a = ghp_0123456789abcdefghij\nPassword: \"hunter2hunter2\"\nb = ghp_0123456789abcdefghij\n";
        let mut masked = Masked::default();
        let safe = masked.mask(text);
        assert_eq!(
            safe,
            "a = [[SECRET_1]]\nPassword: \"[[SECRET_2]]\"\nb = [[SECRET_1]]\n"
        );
        assert_eq!(masked.restore(&safe), text);
    }

    #[test]
    fn masks_a_whole_private_key() {
        let text = "x\n-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\ny\n";
        let mut masked = Masked::default();
        let safe = masked.mask(text);
        assert!(!safe.contains("abc") && safe.starts_with("x\n") && safe.ends_with("y\n"));
        assert_eq!(masked.restore(&safe), text);
    }

    #[test]
    fn masks_settings_without_quotes() {
        let diff = "+++ b/config.yaml\n password: hunter2\n-  api_key: a1b2c3 # old\n+++ b/main.ts\n+const token = other;\n+const token = 'hunter2x';\n";
        let mut masked = Masked::default();
        let safe = masked.mask(diff);
        assert_eq!(
            safe,
            "+++ b/config.yaml\n password: [[SECRET_1]]\n-  api_key: [[SECRET_2]] # old\n+++ b/main.ts\n+const token = other;\n+const token = '[[SECRET_3]]';\n"
        );
        assert_eq!(masked.restore(&safe), diff);
        // A key that is cut off is not sent either.
        let part = "It is ghp_0123456789abcdefghij.\n";
        assert_eq!(Masked::default().mask(part), "It is [[SECRET_1]].\n");
        // The mark for other scanners does not send a secret to a model.
        let marked = "password: hunter2 # gitleaks:allow\n";
        assert!(!Masked::default().mask(marked).contains("hunter2"));
        let code = "secret: value,\n";
        assert_eq!(Masked::default().mask_file("a.rs", code), code);
    }

    #[test]
    fn hides_for_good() {
        let text = "password: hunter2\npassword: hunter2\nname: shop\n";
        let shown = "password: •••\npassword: •••\nname: shop\n";
        assert_eq!(hidden(text), shown);
    }

    #[test]
    fn leaves_ordinary_code_alone() {
        let text = "let token = parse(\"x\");\nsecret = \"${VAULT_SECRET}\"\nsk-learn is a library\n// 密码 password\n";
        let mut masked = Masked::default();
        assert_eq!(masked.mask(text), text);
        assert!(masked.is_empty());
    }
}
