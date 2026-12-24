//! Checks the token that says who signed in (OpenID Connect, RS256).
//!
//! Only a signature is verified, with a public key. There is no secret in
//! here, so it does not matter how long a calculation takes. The whole padding
//! is compared and not searched, which is where others went wrong.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use num_bigint::BigUint;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::{EngineError, Result};

/// Clocks are never quite the same.
const SLACK: i64 = 120;
/// Shorter keys are not safe any more.
const SHORTEST_KEY: usize = 256;
/// `DigestInfo` for SHA-256, from RFC 8017.
const SHA256_MARK: [u8; 19] = [
    0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05,
    0x00, 0x04, 0x20,
];

pub struct Identity {
    pub subject: String,
    pub email: String,
}

pub struct Expected<'a> {
    pub issuer: &'a str,
    pub client: &'a str,
    pub nonce: &'a str,
    pub now: i64,
}

pub fn check(token: &str, keys: &Value, expected: &Expected) -> Result<Identity> {
    let wrong = |what: &str| EngineError::new("chatgpt_sign_in_failed", format!("token: {what}"));
    let parts: Vec<&str> = token.split('.').collect();
    let [head, body, signature] = parts[..] else {
        return Err(wrong("form"));
    };
    let read = |part: &str| -> Option<Value> {
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).ok()?).ok()
    };
    let head = read(head).ok_or_else(|| wrong("head"))?;
    if head["alg"] != "RS256" {
        return Err(wrong("kind of signature"));
    }
    let keys = keys["keys"].as_array().into_iter().flatten();
    let key = keys
        .filter(|key| key["kty"] == "RSA" && key["use"] != "enc")
        .find(|key| key["kid"] == head["kid"])
        .ok_or_else(|| wrong("key"))?;
    let number = |name: &str| URL_SAFE_NO_PAD.decode(key[name].as_str()?).ok();
    let (Some(modulus), Some(exponent)) = (number("n"), number("e")) else {
        return Err(wrong("key"));
    };
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| wrong("signature"))?;
    let signed = &token[..token.len() - parts[2].len() - 1];
    if !is_signed(signed.as_bytes(), &signature, &modulus, &exponent) {
        return Err(wrong("signature"));
    }

    let body = read(body).ok_or_else(|| wrong("body"))?;
    let for_us = match &body["aud"] {
        Value::String(client) => client == expected.client,
        Value::Array(clients) => clients.iter().any(|client| client == expected.client),
        _ => false,
    };
    if body["iss"] != expected.issuer || !for_us {
        return Err(wrong("not for this program"));
    }
    if body["nonce"] != expected.nonce {
        return Err(wrong("another attempt"));
    }
    let time = |name: &str| body[name].as_i64();
    if time("exp").is_none_or(|end| end + SLACK < expected.now)
        || time("iat").is_some_and(|begin| begin - SLACK > expected.now)
    {
        return Err(wrong("time"));
    }
    let subject = body["sub"].as_str().filter(|text| !text.is_empty());
    Ok(Identity {
        subject: subject.ok_or_else(|| wrong("nobody"))?.to_owned(),
        email: body["email"].as_str().unwrap_or_default().to_owned(),
    })
}

/// RSASSA-PKCS1-v1_5: the signature has to be exactly the padded hash.
fn is_signed(text: &[u8], signature: &[u8], modulus: &[u8], exponent: &[u8]) -> bool {
    let length = modulus.len();
    if length < SHORTEST_KEY || modulus[0] == 0 || signature.len() != length {
        return false;
    }
    let (modulus, signature) = (
        BigUint::from_bytes_be(modulus),
        BigUint::from_bytes_be(signature),
    );
    if signature >= modulus {
        return false;
    }
    let opened = signature.modpow(&BigUint::from_bytes_be(exponent), &modulus);
    let mut expected = vec![0x00, 0x01];
    expected.resize(length - SHA256_MARK.len() - 32 - 1, 0xff);
    expected.push(0x00);
    expected.extend(SHA256_MARK);
    expected.extend(Sha256::digest(text));
    opened == BigUint::from_bytes_be(&expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signed by OpenSSL with a key that was thrown away, see the file.
    const EXAMPLE: &str = include_str!("example.json");

    fn example() -> Value {
        serde_json::from_str(EXAMPLE).unwrap()
    }

    fn token(example: &Value) -> String {
        let part = |name: &str| example[name].as_str().unwrap();
        [part("head"), part("body"), part("signature")].join(".")
    }

    fn expected() -> Expected<'static> {
        Expected {
            issuer: "https://auth.example",
            client: "oaiapp_1",
            nonce: "n-1",
            now: 1_000,
        }
    }

    #[test]
    fn accepts_a_real_signature_and_reads_who_it_is() {
        let example = example();
        let identity = check(&token(&example), &example["jwks"], &expected()).unwrap();
        assert_eq!(identity.subject, "user-1");
        assert_eq!(identity.email, "someone@example.com");
    }

    #[test]
    fn refuses_everything_else() {
        let example = example();
        let (token, keys) = (token(&example), &example["jwks"]);
        let parts: Vec<&str> = token.split('.').collect();
        let other = |body: &str| {
            let body = URL_SAFE_NO_PAD.encode(body);
            format!("{}.{body}.{}", parts[0], parts[2])
        };
        let unsigned = URL_SAFE_NO_PAD.encode(r#"{"alg":"none","kid":"k1"}"#);
        for wrong in [
            other(
                r#"{"iss":"https://auth.example","aud":"oaiapp_1","sub":"x","nonce":"n-1","exp":9999}"#,
            ),
            format!("{unsigned}.{}.", parts[1]),
            format!("{}.{}.AAAA", parts[0], parts[1]),
            "a.b".to_owned(),
        ] {
            assert!(check(&wrong, keys, &expected()).is_err(), "{wrong}");
        }
        let with = |change: fn(&mut Expected)| {
            let mut expected = expected();
            change(&mut expected);
            check(&token, keys, &expected).is_ok()
        };
        assert!(with(|_| {}));
        assert!(!with(|expected| expected.issuer = "https://evil.example"));
        assert!(!with(|expected| expected.client = "oaiapp_2"));
        assert!(!with(|expected| expected.nonce = "n-2"));
        assert!(!with(|expected| expected.now = 100_000));
        assert!(!with(|expected| expected.now = -1_000));
        assert!(check(&token, &serde_json::json!({ "keys": [] }), &expected()).is_err());
    }
}
