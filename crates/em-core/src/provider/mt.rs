//! Text translation through cloud or local LLM providers.

use std::time::Duration;

use serde_json::{json, Value};

use super::http::{check_url, client, send};
use super::{lang_name, Api, Endpoint, Formality};
use crate::error::{AppError, AppResult, ErrorCode};

const PROMPT: &str = include_str!("prompts/translate.txt");

/// What one translation needs besides the text.
#[derive(Debug, Clone)]
pub struct MtRequest<'a> {
    pub text: &'a str,
    pub source: &'a str,
    pub target: &'a str,
    pub formality: Formality,
    /// Earlier utterances, oldest first, for context only.
    pub context: &'a [String],
}

pub fn system_prompt(r: &MtRequest) -> String {
    let formality = match (r.formality, r.target) {
        (Formality::Normal, _) => "Use a neutral, natural register.",
        (Formality::Polite, "ja") => "Use polite Japanese (teineigo, desu/masu form).",
        (Formality::VeryPolite, "ja") => {
            "Use respectful business Japanese (keigo: sonkeigo and kenjougo where natural)."
        }
        (Formality::Polite, _) => "Use a polite, professional register.",
        (Formality::VeryPolite, _) => "Use a very formal, deferential business register.",
    };
    let mut p = PROMPT
        .replace("{source}", lang_name(r.source))
        .replace("{target}", lang_name(r.target))
        .replace("{formality}", formality);
    if !r.context.is_empty() {
        p.push_str("\nEarlier in this conversation (context only, do not translate):\n");
        for c in r.context {
            p.push_str("- ");
            p.push_str(c);
            p.push('\n');
        }
    }
    p
}

/// Models sometimes wrap the answer in quotes or add a trailing newline.
pub fn clean(answer: &str) -> String {
    let t = answer.trim();
    let quotes = [('"', '"'), ('“', '”'), ('「', '」'), ('\'', '\'')];
    for (a, b) in quotes {
        if t.chars().count() > 2 && t.starts_with(a) && t.ends_with(b) {
            let inner = &t[a.len_utf8()..t.len() - b.len_utf8()];
            if !inner.contains(a) && !inner.contains(b) {
                return inner.trim().to_string();
            }
        }
    }
    t.to_string()
}

fn deepl_lang(code: &str, target: bool) -> String {
    match (code, target) {
        ("en", true) => "EN-US".into(),
        (c, _) => c.to_ascii_uppercase(),
    }
}

fn bad(detail: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::ProviderBadResponse, detail)
}

/// Translate with `ep`. Fails fast: callers fall back to Apple Translation.
pub async fn translate(ep: &Endpoint, r: &MtRequest<'_>, timeout: Duration) -> AppResult<String> {
    let http = client();
    let out = match ep.api {
        Api::OpenAiCompatible => {
            let url = format!("{}/chat/completions", ep.base_url);
            check_url(ep, &url)?;
            let body = json!({
                "model": ep.mt_model,
                "temperature": 0.2,
                "messages": [
                    { "role": "system", "content": system_prompt(r) },
                    { "role": "user", "content": r.text },
                ],
            });
            let mut req = http.post(&url).json(&body).timeout(timeout);
            if let Some(k) = &ep.key {
                req = req.bearer_auth(k);
            }
            let v: Value = send(req).await?.json().await.map_err(bad)?;
            v.pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .map(clean)
                .ok_or_else(|| bad("no choices"))?
        }
        Api::Gemini => {
            let url = format!("{}/models/{}:generateContent", ep.base_url, ep.mt_model);
            check_url(ep, &url)?;
            let body = json!({
                "systemInstruction": { "parts": [{ "text": system_prompt(r) }] },
                "contents": [{ "role": "user", "parts": [{ "text": r.text }] }],
                "generationConfig": { "temperature": 0.2 },
            });
            let req = http
                .post(&url)
                .header("x-goog-api-key", ep.key.clone().unwrap_or_default())
                .json(&body)
                .timeout(timeout);
            let v: Value = send(req).await?.json().await.map_err(bad)?;
            let parts = v
                .pointer("/candidates/0/content/parts")
                .and_then(Value::as_array)
                .ok_or_else(|| bad("no candidates"))?;
            clean(&parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<String>())
        }
        Api::DeepL => {
            let key = ep.key.clone().unwrap_or_default();
            // Free-plan keys end in ":fx" and use a different host.
            let base = if key.ends_with(":fx") { "https://api-free.deepl.com" } else { ep.base_url.as_str() };
            let url = format!("{base}/v2/translate");
            check_url(ep, &url)?;
            let mut body = json!({
                "text": [r.text],
                "source_lang": deepl_lang(r.source, false),
                "target_lang": deepl_lang(r.target, true),
            });
            if r.target == "ja" || r.target == "de" || r.target == "fr" {
                body["formality"] = json!(if r.formality == Formality::Normal { "default" } else { "prefer_more" });
            }
            let req =
                http.post(&url).header("Authorization", format!("DeepL-Auth-Key {key}")).json(&body).timeout(timeout);
            let v: Value = send(req).await?.json().await.map_err(bad)?;
            v.pointer("/translations/0/text")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| bad("no translations"))?
        }
        Api::Apple | Api::Qwen3 | Api::ElevenLabs => {
            return Err(AppError::new(ErrorCode::ProviderNotConfigured, format!("{} cannot translate text", ep.name)))
        }
    };
    if out.trim().is_empty() {
        return Err(bad("empty translation"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_carries_languages_register_and_context() {
        let ctx = vec!["Halo semuanya.".to_string()];
        let p = system_prompt(&MtRequest {
            text: "x",
            source: "id",
            target: "ja",
            formality: Formality::VeryPolite,
            context: &ctx,
        });
        assert!(p.contains("from Indonesian to Japanese"));
        assert!(p.contains("keigo"));
        assert!(p.contains("- Halo semuanya."));
        let p = system_prompt(&MtRequest {
            text: "x",
            source: "en",
            target: "id",
            formality: Formality::Normal,
            context: &[],
        });
        assert!(!p.contains("Earlier in this conversation"));
        assert!(!p.contains("{"), "all placeholders filled");
    }

    #[test]
    fn clean_strips_wrapping_quotes_only() {
        assert_eq!(clean("  「承知しました。」\n"), "承知しました。");
        assert_eq!(clean("\"Sure.\""), "Sure.");
        assert_eq!(clean("He said \"hi\" twice"), "He said \"hi\" twice");
        assert_eq!(clean("\"a\" and \"b\""), "\"a\" and \"b\"");
    }

    #[test]
    fn deepl_language_codes() {
        assert_eq!(deepl_lang("en", true), "EN-US");
        assert_eq!(deepl_lang("en", false), "EN");
        assert_eq!(deepl_lang("ja", true), "JA");
    }
}
