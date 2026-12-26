//! Known providers. Adding one that speaks a known format means adding a row.

use std::net::IpAddr;

use reqwest::Url;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Anthropic,
    OpenAiResponses,
    ChatCompletions,
}

/// How a Chat Completions provider can be told to answer in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JsonSupport {
    /// `response_format: json_schema`
    Schema,
    /// `response_format: json_object`; the schema goes into the prompt.
    Object,
    /// Nothing but the prompt.
    Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ProviderSpec {
    pub id: &'static str,
    /// Unless the user has given it a name.
    #[serde(skip)]
    pub name: &'static str,
    #[serde(skip)]
    pub protocol: Protocol,
    /// Empty when the user has to enter the address.
    pub base_url: &'static str,
    /// Filled in until the user picks another one. Empty means: choose from
    /// the list the provider returns.
    pub model: &'static str,
    pub needs_key: bool,
    /// Variable that is read when no key is stored.
    pub variable: Option<&'static str>,
    #[serde(skip)]
    pub json: JsonSupport,
    /// The owner of this project has an account and can test it.
    pub primary: bool,
    /// Paid by a plan. The user signs in, and there is no key to enter.
    pub plan: bool,
    /// Where an ordinary key can ask for the credit that is left.
    #[serde(skip)]
    pub balance: Option<&'static str>,
    /// Not everybody can get it, so only those who have set it up see it.
    #[serde(skip)]
    pub private: bool,
}

/// The one whose address the user enters.
pub const CUSTOM: &str = "custom";

const COMPATIBLE: ProviderSpec = ProviderSpec {
    id: "",
    name: "",
    protocol: Protocol::ChatCompletions,
    base_url: "",
    model: "",
    needs_key: true,
    variable: None,
    json: JsonSupport::Prompt,
    primary: false,
    plan: false,
    balance: None,
    private: false,
};

pub const PROVIDERS: &[ProviderSpec] = &[
    ProviderSpec {
        id: "anthropic",
        name: "Claude (Anthropic)",
        protocol: Protocol::Anthropic,
        base_url: "https://api.anthropic.com",
        model: "claude-opus-5-6",
        variable: Some("ANTHROPIC_API_KEY"),
        primary: true,
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "openai",
        // Not only "OpenAI": ChatGPT is from the same company, and stands beside it in every list.
        name: "OpenAI API",
        protocol: Protocol::OpenAiResponses,
        base_url: "https://api.openai.com/v1",
        model: "gpt-6.3-astra",
        variable: Some("OPENAI_API_KEY"),
        primary: true,
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "chatgpt",
        name: "ChatGPT",
        protocol: Protocol::OpenAiResponses,
        base_url: crate::chatgpt::API,
        plan: true,
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "deepseek",
        name: "DeepSeek",
        base_url: "https://api.deepseek.com",
        model: "deepseek-v4-pro",
        variable: Some("DEEPSEEK_API_KEY"),
        json: JsonSupport::Object,
        primary: true,
        balance: Some("/user/balance"),
        ..COMPATIBLE
    },
    // Our own gateway to models on this computer. It asks for a key only if that
    // is turned on there.
    ProviderSpec {
        id: "owo-ai-studio",
        name: "OwO! AI Studio",
        base_url: "http://127.0.0.1:8787/v1",
        needs_key: false,
        json: JsonSupport::Schema,
        primary: true,
        private: true,
        ..COMPATIBLE
    },
    // Any other gateway or server. The user enters its address and may name it.
    ProviderSpec {
        id: CUSTOM,
        name: "Custom gateway",
        needs_key: false,
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "ollama",
        name: "Ollama",
        base_url: "http://127.0.0.1:11434/v1",
        needs_key: false,
        json: JsonSupport::Schema,
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "lmstudio",
        name: "LM Studio",
        base_url: "http://127.0.0.1:1234/v1",
        needs_key: false,
        json: JsonSupport::Schema,
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "gemini",
        name: "Google Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        variable: Some("GEMINI_API_KEY"),
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "openrouter",
        name: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        variable: Some("OPENROUTER_API_KEY"),
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "mistral",
        name: "Mistral",
        base_url: "https://api.mistral.ai/v1",
        variable: Some("MISTRAL_API_KEY"),
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "qwen",
        name: "Qwen (Alibaba Cloud)",
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        variable: Some("DASHSCOPE_API_KEY"),
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "moonshot",
        name: "Kimi (Moonshot)",
        base_url: "https://api.moonshot.cn/v1",
        variable: Some("MOONSHOT_API_KEY"),
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "zhipu",
        name: "GLM (Zhipu)",
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        variable: Some("ZHIPUAI_API_KEY"),
        ..COMPATIBLE
    },
    ProviderSpec {
        id: "xai",
        name: "xAI",
        base_url: "https://api.x.ai/v1",
        variable: Some("XAI_API_KEY"),
        ..COMPATIBLE
    },
];

pub fn find_provider(id: &str) -> Option<&'static ProviderSpec> {
    PROVIDERS.iter().find(|spec| spec.id == id)
}

/// True for this computer and private networks. The address decides, not the
/// name of the provider: an Ollama on a rented server is not local.
pub fn is_local_url(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }
    match host.trim_matches(['[', ']']).parse() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
        }
        Err(_) => false,
    }
}

/// Only this computer, and nobody else in the own network. A name such as
/// `nas.local` does not say it.
pub fn is_this_computer(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default();
    let address = host.trim_matches(['[', ']']).parse::<IpAddr>();
    host == "localhost"
        || host.ends_with(".localhost")
        || address.is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_addresses_are_safe() {
        for (index, spec) in PROVIDERS.iter().enumerate() {
            assert!(
                PROVIDERS[index + 1..]
                    .iter()
                    .all(|other| other.id != spec.id)
            );
            let safe = spec.base_url.starts_with("https://") || is_local_url(spec.base_url);
            assert!(safe || spec.base_url.is_empty(), "{}", spec.id);
        }
    }

    #[test]
    fn only_private_addresses_are_local() {
        for url in [
            "http://127.0.0.1:1/v1",
            "http://localhost",
            "http://[::1]:8080",
            "http://192.168.1.4",
            "http://box.local",
        ] {
            assert!(is_local_url(url), "{url}");
        }
        for url in [
            "https://api.openai.com",
            "http://8.8.8.8",
            "http://localhost.evil.com",
            "nonsense",
        ] {
            assert!(!is_local_url(url), "{url}");
        }
    }

    #[test]
    fn tells_this_computer_from_the_own_network() {
        for url in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:1",
            "http://[::1]:1/v1",
        ] {
            assert!(is_this_computer(url) && is_local_url(url), "{url}");
        }
        for url in [
            "http://192.168.1.20:11434/v1",
            "http://nas.local/v1",
            "http://[fd00::1]/v1",
        ] {
            assert!(!is_this_computer(url) && is_local_url(url), "{url}");
        }
        assert!(!is_this_computer("https://localhost.example") && !is_this_computer(""));
    }
}
