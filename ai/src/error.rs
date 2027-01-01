use std::{fmt, time::Duration};

use serde_json::Value;

use crate::{Account, Key};

/// Lo que puede fallar, según lo que tiene que hacer el usuario. La app pone el texto, traducido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// La clave no vale o no tiene permiso.
    Key,
    /// Se ha acabado el saldo o el límite de gasto.
    Credit,
    /// El servicio está saturado. Con cuánto esperar, si lo dice.
    Busy(Option<Duration>),
    /// Se ha llegado a un límite de peticiones, con lo que dice el servicio.
    Limit(String),
    /// El documento o la conversación no caben en el modelo.
    TooLong,
    /// Ese modelo no existe, o la dirección no es la de un servicio.
    Model,
    /// No hay conexión.
    Offline,
    /// El programa de los modelos de este equipo no está abierto.
    LocalOff,
    Timeout,
    /// La dirección no está cifrada, y se enviaría la clave a la vista.
    Exposed,
    /// Otro error, con lo que dice el servicio, en su idioma y sin la clave.
    Service(String),
    /// La respuesta no se entiende o se ha cortado a medias.
    Broken,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Service(said) => write!(f, "service error: {said}"),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    /// Volver a intentarlo igual puede servir.
    pub fn is_passing(&self) -> bool {
        matches!(self, Self::Busy(_) | Self::Limit(_) | Self::Offline | Self::LocalOff | Self::Timeout | Self::Broken | Self::Service(_))
    }

    /// Por el código de la respuesta y lo que trae.
    pub(crate) fn from_status(status: u16, body: &str, wait: Option<Duration>, key: Option<&Key>) -> Self {
        let body = serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
        // Google contesta con una lista de un elemento.
        let body = body.get(0).unwrap_or(&body);
        let error = body.get("error").unwrap_or(body);
        // `{"error": "…"}`, `{"error": {"message": "…"}}`, `{"message": "…"}` o `{"detail": "…"}`.
        let said = [error, &error["message"], &error["detail"]].into_iter().find_map(Value::as_str).unwrap_or_default();
        let kind = [&error["code"], &error["type"], &error["status"]].map(|v| v.as_str().unwrap_or_default()).join(" ").to_lowercase();
        let low = said.to_lowercase();
        let any = |words: &[&str]| words.iter().any(|word| kind.contains(word) || low.contains(word));
        match status {
            401 | 403 => Self::Key,
            402 => Self::Credit,
            // Google dice que la clave no vale con un 400.
            400 if any(&["api_key_invalid", "api key not valid", "invalid api key"]) => Self::Key,
            // Google habla de «billing» en cualquier límite, también en los gratuitos.
            429 if kind.contains("resource_exhausted") => Self::Limit(clean(said, key)),
            400 | 429 if any(&["insufficient_quota", "credit balance", "billing", "spend limit"]) => Self::Credit,
            413 => Self::TooLong,
            400 | 422 | 429 if any(&["context_length", "context length", "context window", "prompt is too long", "too large", "maximum context"]) => Self::TooLong,
            404 => Self::Model,
            429 => Self::Limit(clean(said, key)),
            503 | 529 => Self::Busy(wait),
            _ => {
                let said = clean(said, key);
                Self::Service(if said.is_empty() { format!("HTTP {status}") } else { said })
            }
        }
    }

    /// Un error que llega en medio de una respuesta que había empezado bien.
    pub(crate) fn from_stream(error: &Value, key: Option<&Key>) -> Self {
        let code = error["code"].as_u64().and_then(|code| u16::try_from(code).ok());
        let status = code.unwrap_or(match error["type"].as_str().unwrap_or_default() {
            "overloaded_error" => 529,
            "rate_limit_error" => 429,
            "authentication_error" | "permission_error" => 403,
            "billing_error" => 402,
            "request_too_large" => 413,
            _ => 400,
        });
        Self::from_status(status, &serde_json::json!({ "error": error }).to_string(), None, key)
    }

    pub(crate) fn from_net(error: &ureq::Error, account: &Account) -> Self {
        use std::io::ErrorKind;
        match error {
            ureq::Error::Timeout(_) => Self::Timeout,
            ureq::Error::BadUri(_) | ureq::Error::Http(_) => Self::Model,
            ureq::Error::Protocol(_) | ureq::Error::BodyStalled | ureq::Error::LargeResponseHeader(..) => Self::Broken,
            ureq::Error::Io(error) if matches!(error.kind(), ErrorKind::UnexpectedEof | ErrorKind::InvalidData) => Self::Broken,
            _ if account.is_local() => Self::LocalOff,
            _ => Self::Offline,
        }
    }
}

/// Lo que dice el servicio, en una línea, sin la clave y sin alargarse.
fn clean(said: &str, key: Option<&Key>) -> String {
    let said = match key {
        Some(key) => said.replace(key.reveal(), "…"),
        None => said.into(),
    };
    said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_status() {
        let of = |status, body: &str| Error::from_status(status, body, None, Key::new("sk-9").as_ref());
        assert_eq!(of(401, r#"{"detail":"Invalid API Key"}"#), Error::Key);
        assert_eq!(of(400, r#"[{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT"}}]"#), Error::Key);
        assert_eq!(of(429, r#"{"error":{"message":"You exceeded your current quota","type":"insufficient_quota","code":"insufficient_quota"}}"#), Error::Credit);
        assert_eq!(of(400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low"}}"#), Error::Credit);
        assert_eq!(of(400, r#"{"error":{"message":"…","code":"context_length_exceeded"}}"#), Error::TooLong);
        assert_eq!(of(400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long: 9 tokens"}}"#), Error::TooLong);
        assert_eq!(of(404, r#"{"error":"model 'x' not found"}"#), Error::Model);
        assert_eq!(of(529, ""), Error::Busy(None));
        let google =
            r#"[{"error":{"code":429,"message":"You exceeded your current quota, please check your plan and billing details.\n Retry in 9s.","status":"RESOURCE_EXHAUSTED"}}]"#;
        assert_eq!(of(429, google), Error::Limit("You exceeded your current quota, please check your plan and billing details. Retry in 9s.".into()));
        assert_eq!(of(503, r#"[{"error":{"code":503,"message":"The model is overloaded.","status":"UNAVAILABLE"}}]"#), Error::Busy(None));
        assert_eq!(of(500, "<html>"), Error::Service("HTTP 500".into()));
        assert_eq!(of(400, r#"{"object":"error","message":"mal:\n la clave sk-9"}"#), Error::Service("mal: la clave …".into()));
    }

    #[test]
    fn in_the_stream() {
        let of = |error: &str| Error::from_stream(&serde_json::from_str(error).unwrap(), None);
        assert_eq!(of(r#"{"type":"overloaded_error","message":"Overloaded"}"#), Error::Busy(None));
        assert_eq!(of(r#"{"message":"vaya"}"#), Error::Service("vaya".into()));
    }
}
