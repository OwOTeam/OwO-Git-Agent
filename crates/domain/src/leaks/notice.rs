//! What the system shows about secrets that were pushed. It can appear on a
//! locked screen, so it names the project and the services, and nothing else.

use crate::model::Language;
use crate::secrets::Kind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub text: String,
}

/// More names than this do not fit.
const MOST_NAMES: usize = 3;

/// `found` has the kind of each secret and the service it opens.
pub fn notice(project: &str, found: &[(Kind, Option<String>)], language: Language) -> Notice {
    let count = found.len();
    let mut names: Vec<String> = Vec::new();
    for (kind, service) in found {
        let name = match service {
            Some(service) => service.clone(),
            None => name(*kind, language).to_owned(),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let hidden = names.len() > MOST_NAMES;
    names.truncate(MOST_NAMES);
    let (comma, more) = match language {
        Language::Chinese => ("、", "等"),
        _ => (", ", " …"),
    };
    let names = names.join(comma) + if hidden { more } else { "" };
    let (title, text) = match language {
        Language::Chinese => (
            format!("{project}：{count} 个密钥需要更换"),
            format!("{names}。已经推送出去了，请在 OwO! Git Agent 里查看怎么处理。"),
        ),
        Language::German if count == 1 => (
            format!("{project}: Ein Geheimnis muss ausgetauscht werden"),
            format!("{names}. Es wurde gepusht. Was zu tun ist, steht in OwO! Git Agent."),
        ),
        Language::German => (
            format!("{project}: {count} Geheimnisse müssen ausgetauscht werden"),
            format!("{names}. Sie wurden gepusht. Was zu tun ist, steht in OwO! Git Agent."),
        ),
        Language::English if count == 1 => (
            format!("{project}: a secret has to be replaced"),
            format!("{names}. It was pushed. Open OwO! Git Agent to see what to do."),
        ),
        Language::English => (
            format!("{project}: {count} secrets have to be replaced"),
            format!("{names}. They were pushed. Open OwO! Git Agent to see what to do."),
        ),
    };
    Notice { title, text }
}

fn name(kind: Kind, language: Language) -> &'static str {
    let words = match kind {
        Kind::PrivateKey => ["private key", "私钥", "privater Schlüssel"],
        Kind::File => ["file with keys", "密钥文件", "Datei mit Schlüsseln"],
        _ => ["key", "密钥", "Schlüssel"],
    };
    match language {
        Language::English => words[0],
        Language::Chinese => words[1],
        Language::German => words[2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_which_project_and_which_services() {
        let key = |service: &str| (Kind::Key, Some(service.to_owned()));
        let one = notice("shop", &[key("GitHub")], Language::English);
        assert_eq!(one.title, "shop: a secret has to be replaced");
        assert!(one.text.starts_with("GitHub. It was pushed."));
        let found = [key("GitHub"), key("GitHub"), (Kind::PrivateKey, None)];
        let two = notice("shop", &found, Language::Chinese);
        assert_eq!(two.title, "shop：3 个密钥需要更换");
        assert!(two.text.starts_with("GitHub、私钥。"));
        let many = ["GitHub", "AWS", "npm", "Stripe"].map(key);
        let many = notice("shop", &many, Language::German);
        assert!(
            many.text.starts_with("GitHub, AWS, npm …. "),
            "{}",
            many.text
        );
    }
}
