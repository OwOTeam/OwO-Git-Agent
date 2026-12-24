//! Keys whose shape gives them away. The shapes follow the rules of gitleaks
//! (MIT licence, see `docs/THIRD_PARTY.md`).

use std::sync::LazyLock;

/// Which characters come after the beginning.
#[derive(Clone, Copy)]
enum Letters {
    Hex,
    /// Letters and digits.
    Plain,
    /// Also `-` and `_`.
    Word,
    /// Also `.`, `+`, `/` and `=`.
    Wide,
}

use Letters::{Hex, Plain, Wide, Word};

impl Letters {
    fn has(self, letter: u8) -> bool {
        match self {
            Hex => letter.is_ascii_hexdigit(),
            Plain => letter.is_ascii_alphanumeric(),
            Word => letter.is_ascii_alphanumeric() || b"-_".contains(&letter),
            Wide => letter.is_ascii_alphanumeric() || b"-_.+/=".contains(&letter),
        }
    }
}

struct Shape {
    service: &'static str,
    start: &'static str,
    letters: Letters,
    /// How many of them follow.
    least: usize,
    most: usize,
}

const fn shape(
    service: &'static str,
    start: &'static str,
    letters: Letters,
    least: usize,
    most: usize,
) -> Shape {
    Shape {
        service,
        start,
        letters,
        least,
        most,
    }
}

/// Longer beginnings come before shorter ones that they contain.
const SHAPES: &[Shape] = &[
    shape("GitHub", "ghp_", Plain, 36, 36),
    shape("GitHub", "gho_", Plain, 36, 36),
    shape("GitHub", "ghu_", Plain, 36, 36),
    shape("GitHub", "ghs_", Plain, 36, 36),
    shape("GitHub", "ghr_", Plain, 36, 36),
    shape("GitHub", "github_pat_", Word, 82, 82),
    shape("GitLab", "glpat-", Wide, 20, 320),
    shape("GitLab", "gldt-", Word, 20, 20),
    shape("GitLab", "glft-", Word, 20, 20),
    shape("GitLab", "glptt-", Hex, 40, 40),
    shape("GitLab", "glrt-", Wide, 20, 320),
    shape("GitLab", "glcbt-", Word, 22, 40),
    shape("GitLab", "gloas-", Word, 64, 64),
    shape("GitLab", "glsoat-", Word, 20, 20),
    shape("GitLab", "glagent-", Word, 50, 50),
    shape("GitLab", "GR1348941", Word, 20, 20),
    shape("AWS", "AKIA", Plain, 16, 16),
    shape("AWS", "ASIA", Plain, 16, 16),
    shape("AWS", "ABIA", Plain, 16, 16),
    shape("AWS", "ACCA", Plain, 16, 16),
    shape("AWS", "ABSK", Wide, 109, 271),
    shape("Google", "AIza", Word, 35, 35),
    shape("Google", "GOCSPX-", Word, 28, 28),
    shape("Alibaba Cloud", "LTAI", Plain, 20, 20),
    shape("Tencent Cloud", "AKID", Plain, 32, 32),
    shape("DigitalOcean", "doo_v1_", Hex, 64, 64),
    shape("DigitalOcean", "dop_v1_", Hex, 64, 64),
    shape("DigitalOcean", "dor_v1_", Hex, 64, 64),
    shape("Cloudflare", "v1.0-", Word, 171, 171),
    shape("Heroku", "HRKU-AA", Word, 58, 58),
    shape("Fly.io", "fm2_", Wide, 100, 2000),
    shape("Fly.io", "fo1_", Word, 43, 43),
    shape("Databricks", "dapi", Hex, 32, 32),
    shape("Anthropic", "sk-ant-", Word, 80, 120),
    shape("OpenAI", "sk-proj-", Word, 100, 200),
    shape("OpenAI", "sk-svcacct-", Word, 100, 200),
    shape("OpenAI", "sk-admin-", Word, 100, 200),
    shape("OpenRouter", "sk-or-v1-", Hex, 64, 64),
    // DeepSeek, older keys of OpenAI and many others.
    shape("AI", "sk-", Plain, 32, 64),
    shape("Hugging Face", "hf_", Plain, 34, 34),
    shape("Hugging Face", "api_org_", Plain, 34, 34),
    shape("Perplexity", "pplx-", Plain, 48, 48),
    shape("Groq", "gsk_", Plain, 52, 52),
    shape("Replicate", "r8_", Plain, 37, 37),
    shape("Slack", "xoxb-", Word, 24, 120),
    shape("Slack", "xoxp-", Word, 24, 120),
    shape("Slack", "xoxe-", Word, 24, 200),
    shape("Slack", "xoxa-", Word, 24, 120),
    shape("Slack", "xoxs-", Word, 24, 120),
    shape("Slack", "xapp-", Word, 24, 120),
    shape("Slack", "hooks.slack.com/services/", Wide, 43, 56),
    shape("Discord", "discord.com/api/webhooks/", Wide, 80, 100),
    shape("Notion", "ntn_", Plain, 46, 46),
    shape("Linear", "lin_api_", Plain, 40, 40),
    shape("Postman", "PMAK-", Word, 59, 59),
    shape("Sentry", "sntryu_", Hex, 64, 64),
    shape("Sentry", "sntrys_", Wide, 80, 500),
    shape("Grafana", "glsa_", Word, 41, 41),
    shape("Grafana", "glc_", Wide, 32, 400),
    shape("Vault", "hvs.", Word, 90, 120),
    shape("Vault", "hvb.", Word, 138, 300),
    shape("Doppler", "dp.pt.", Plain, 43, 43),
    shape("Pulumi", "pul-", Hex, 40, 40),
    shape("1Password", "ops_eyJ", Wide, 250, 2000),
    shape("age", "AGE-SECRET-KEY-1", Plain, 58, 58),
    shape("npm", "npm_", Plain, 36, 36),
    shape("PyPI", "pypi-AgEIcHlwaS5vcmc", Word, 50, 1000),
    shape("RubyGems", "rubygems_", Hex, 48, 48),
    shape("Docker", "dckr_pat_", Word, 27, 27),
    shape("Artifactory", "AKCp", Plain, 69, 69),
    shape("Stripe", "sk_live_", Plain, 10, 99),
    shape("Stripe", "rk_live_", Plain, 10, 99),
    shape("Stripe", "sk_test_", Plain, 10, 99),
    shape("Stripe", "whsec_", Plain, 32, 64),
    shape("Square", "sq0atp-", Word, 22, 60),
    shape("Shopify", "shpat_", Hex, 32, 32),
    shape("Shopify", "shpca_", Hex, 32, 32),
    shape("Shopify", "shppa_", Hex, 32, 32),
    shape("Shopify", "shpss_", Hex, 32, 32),
    shape("Shippo", "shippo_live_", Hex, 40, 40),
    shape("SendGrid", "SG.", Wide, 66, 66),
    shape("Brevo", "xkeysib-", Word, 81, 81),
    shape("PlanetScale", "pscale_", Wide, 35, 80),
    shape("Dynatrace", "dt0c01.", Wide, 89, 89),
];

/// All services whose keys are recognized. Some come more than once.
pub fn services() -> impl Iterator<Item = &'static str> {
    SHAPES.iter().map(|shape| shape.service)
}

/// A key in a line: where it is and which service it opens.
pub struct Known {
    pub service: &'static str,
    pub start: usize,
    pub end: usize,
}

/// The shapes by the first letter of their beginning, so that a line is read
/// only once and not once for every shape.
static BY_LETTER: LazyLock<Vec<Vec<&Shape>>> = LazyLock::new(|| {
    let mut by_letter = vec![Vec::new(); 256];
    for shape in SHAPES {
        by_letter[usize::from(shape.start.as_bytes()[0])].push(shape);
    }
    by_letter
});

/// With `strict`, also keys that are cut off, made up or of a new length.
pub fn find(line: &str, strict: bool) -> Vec<Known> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    let mut inside_word = false;
    while at < bytes.len() {
        let known = if inside_word {
            None
        } else {
            key_at(line, at, strict)
        };
        if let Some(known) = known {
            at = known.end;
            inside_word = true;
            found.push(known);
        } else {
            // In the middle of a word, it is something else.
            inside_word = bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_';
            at += 1;
        }
    }
    found
}

fn key_at(line: &str, start: usize, strict: bool) -> Option<Known> {
    let bytes = &line.as_bytes()[start..];
    for shape in &BY_LETTER[usize::from(bytes[0])] {
        let Some(rest) = bytes.strip_prefix(shape.start.as_bytes()) else {
            continue;
        };
        let letters = rest.iter().take_while(|letter| shape.letters.has(**letter));
        let mut length = letters.count();
        // The end of a sentence is not part of the key.
        while length > 0 && rest[length - 1] == b'.' {
            length -= 1;
        }
        let from = start + shape.start.len();
        let fits = (shape.least..=shape.most).contains(&length);
        let likely = strict && shape.start.len() + length >= 20;
        if likely || (fits && is_random(&line[from..from + length])) {
            let service = shape.service;
            return Some(Known {
                service,
                start,
                end: from + length,
            });
        }
    }
    None
}

/// Examples repeat letters, count up or say what they are.
fn is_random(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let made_up = ["example", "abcdefgh", "12345678", "xxxx", "0000000"];
    !made_up.iter().any(|part| lower.contains(part)) && entropy(text) >= 2.5
}

/// How many bits each letter says, after Shannon. Words have about three,
/// random letters and digits more than four if there are enough of them.
pub fn entropy(text: &str) -> f64 {
    let mut counts = [0_u32; 256];
    for byte in text.bytes() {
        counts[usize::from(byte)] += 1;
    }
    let all = f64::from(u32::try_from(text.len()).unwrap_or(u32::MAX));
    let shares = counts.iter().filter(|count| **count > 0);
    -shares
        .map(|count| f64::from(*count) / all)
        .map(|share| share * share.log2())
        .sum::<f64>()
}
