//! Where a key of a service can be replaced. All pages were opened on
//! 2026-12-24; most of them ask for a sign-in first.

/// The page of the service, or `None` if every customer has a page of their
/// own, or the service runs on a server of the user.
pub fn page_for(service: &str) -> Option<&'static str> {
    PAGES
        .iter()
        .find(|(name, _)| *name == service)
        .map(|(_, page)| *page)
}

const PAGES: &[(&str, &str)] = &[
    ("Alibaba Cloud", "https://ram.console.aliyun.com/manage/ak"),
    ("Anthropic", "https://platform.claude.com/settings/keys"),
    (
        "AWS",
        "https://console.aws.amazon.com/iam/home#/security_credentials",
    ),
    ("Brevo", "https://app.brevo.com/settings/keys/api"),
    (
        "Cloudflare",
        "https://dash.cloudflare.com/profile/api-tokens",
    ),
    (
        "DigitalOcean",
        "https://cloud.digitalocean.com/account/api/tokens",
    ),
    (
        "Docker",
        "https://app.docker.com/settings/personal-access-tokens",
    ),
    ("Doppler", "https://dashboard.doppler.com/"),
    ("Fly.io", "https://fly.io/user/personal_access_tokens"),
    ("GitHub", "https://github.com/settings/tokens"),
    (
        "GitLab",
        "https://gitlab.com/-/user_settings/personal_access_tokens",
    ),
    (
        "Google",
        "https://console.cloud.google.com/apis/credentials",
    ),
    ("Groq", "https://console.groq.com/keys"),
    ("Heroku", "https://dashboard.heroku.com/account"),
    ("Hugging Face", "https://huggingface.co/settings/tokens"),
    ("Linear", "https://linear.app/settings/account/security"),
    ("Notion", "https://www.notion.so/profile/integrations"),
    ("npm", "https://www.npmjs.com/settings/~/tokens"),
    ("OpenAI", "https://platform.openai.com/api-keys"),
    ("OpenRouter", "https://openrouter.ai/settings/keys"),
    ("Perplexity", "https://console.perplexity.ai/"),
    ("PlanetScale", "https://app.planetscale.com/"),
    ("Postman", "https://web.postman.co/settings/me/api-keys"),
    ("Pulumi", "https://app.pulumi.com/account/tokens"),
    ("PyPI", "https://pypi.org/manage/account/token/"),
    ("Replicate", "https://replicate.com/account/api-tokens"),
    ("RubyGems", "https://rubygems.org/profile/api_keys"),
    ("SendGrid", "https://app.sendgrid.com/settings/api_keys"),
    (
        "Sentry",
        "https://sentry.io/settings/account/api/auth-tokens/",
    ),
    ("Shippo", "https://apps.goshippo.com/settings/api"),
    ("Slack", "https://api.slack.com/apps"),
    ("Square", "https://developer.squareup.com/apps"),
    ("Stripe", "https://dashboard.stripe.com/apikeys"),
    (
        "Tencent Cloud",
        "https://console.cloud.tencent.com/cam/capi",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::services;

    #[test]
    fn every_page_belongs_to_a_service_that_is_recognized() {
        let known: Vec<&str> = services().collect();
        for (name, page) in PAGES {
            assert!(known.contains(name), "{name}");
            assert!(page.starts_with("https://"), "{page}");
        }
        assert_eq!(page_for("Vault"), None);
    }
}
