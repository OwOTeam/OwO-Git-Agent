//! Keeps secrets out of text that is sent to a model.
//!
//! This is a safety net for well-known shapes, not a guarantee. The interface
//! says so where it asks for permission to use a cloud model.

/// Files whose content is never sent.
pub fn is_sensitive_path(path: &str) -> bool {
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_lowercase();
    let example = name.ends_with(".example") || name.ends_with(".sample") || name.ends_with(".tpl");
    if example {
        return false;
    }
    name == ".env"
        || name.starts_with(".env.")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || name.starts_with("id_ecdsa")
        || matches!(
            name.as_str(),
            ".netrc"
                | ".npmrc"
                | ".pypirc"
                | ".git-credentials"
                | "credentials.json"
                | "secrets.json"
        )
        || [".pem", ".key", ".p12", ".pfx", ".jks", ".keystore", ".kdbx"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
}

/// Replaced secrets, in the order of their placeholders.
#[derive(Debug, Default)]
pub struct Masked {
    secrets: Vec<String>,
}

const PREFIXES: &[&str] = &[
    "sk-",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "ASIA",
    "AIza",
    "npm_",
    "hf_",
];

const NAMES: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "private_key",
];

impl Masked {
    /// Replaces secrets with numbered placeholders. Calling it again continues
    /// the numbering and reuses the placeholder of a secret seen before.
    pub fn mask(&mut self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut in_key = false;
        for line in text.split_inclusive('\n') {
            if line.contains("-----BEGIN ") && line.contains("PRIVATE KEY") {
                in_key = true;
            }
            if in_key {
                in_key = !line.contains("-----END ");
                let body = line.trim_end_matches(['\n', '\r']);
                result.push_str(&self.placeholder(body));
                result.push_str(&line[body.len()..]);
            } else {
                let line = self.mask_tokens(line);
                result.push_str(&self.mask_assignment(&line));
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

    /// Words that start like a known access token.
    fn mask_tokens(&mut self, line: &str) -> String {
        let is_token_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let mut result = String::with_capacity(line.len());
        let mut rest = line;
        while let Some(start) = rest.find(is_token_char) {
            result.push_str(&rest[..start]);
            rest = &rest[start..];
            let end = rest.find(|c| !is_token_char(c)).unwrap_or(rest.len());
            let word = &rest[..end];
            if word.len() >= 20 && PREFIXES.iter().any(|prefix| word.starts_with(prefix)) {
                result.push_str(&self.placeholder(word));
            } else {
                result.push_str(word);
            }
            rest = &rest[end..];
        }
        result.push_str(rest);
        result
    }

    /// `password = "..."` and similar, with a quoted literal value.
    fn mask_assignment(&mut self, line: &str) -> String {
        let lower = line.to_ascii_lowercase();
        let Some(name_end) = NAMES
            .iter()
            .filter_map(|name| lower.find(name).map(|start| start + name.len()))
            .min()
        else {
            return line.to_owned();
        };
        let Some(sign) = line[name_end..]
            .find(['=', ':'])
            .map(|at| name_end + at + 1)
        else {
            return line.to_owned();
        };
        let Some(open) = line[sign..].find(['"', '\'']).map(|at| sign + at) else {
            return line.to_owned();
        };
        let quote = &line[open..=open];
        let Some(close) = line[open + 1..].find(quote).map(|at| open + 1 + at) else {
            return line.to_owned();
        };
        let value = &line[open + 1..close];
        // Short values and references such as "${TOKEN}" are not secrets.
        let reference = value.contains(['$', '{', '<', ' ']) || value.starts_with("[[");
        if value.len() < 8 || reference {
            return line.to_owned();
        }
        let placeholder = self.placeholder(value);
        format!("{}{placeholder}{}", &line[..=open], &line[close..])
    }
}

fn name(index: usize) -> String {
    format!("[[SECRET_{}]]", index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn leaves_ordinary_code_alone() {
        let text = "let token = parse(\"x\");\nsecret = \"${VAULT_SECRET}\"\nsk-learn is a library\n// 密码 password\n";
        let mut masked = Masked::default();
        assert_eq!(masked.mask(text), text);
        assert!(masked.is_empty());
    }
}
