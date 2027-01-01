use std::{
    io::BufReader,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde_json::Value;
use ureq::{
    Agent, Body,
    http::{Response, header::RETRY_AFTER},
    tls::{RootCerts, TlsConfig},
};

use crate::{Account, Error, Event, Reply, Request, Service, anthropic, openai, sse, talk::Reader};

/// Un modelo que ofrece la cuenta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    /// El que hay que enseñar. Muchas veces es el mismo.
    pub name: String,
}

/// Una respuesta en marcha. Al soltarla se corta.
#[derive(Debug)]
pub struct Running {
    agent: Option<Agent>,
    cancelled: Arc<AtomicBool>,
}

impl Running {
    /// Corta la conexión, y el servicio deja de escribir. Después no llega ningún otro suceso, aunque
    /// uno que ya estuviera en marcha puede acabar.
    pub fn cancel(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(agent) = self.agent.take() {
            agent.shutdown();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// `ring` está marcado como obsoleto por no tener cifrado poscuántico. Se usa porque compila sin más en
/// los tres sistemas y es el que ya lleva Leaf; todos los servicios lo admiten.
#[allow(deprecated)]
fn crypto() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn agent(account: &Account) -> Agent {
    let tls = TlsConfig::builder()
        // Los certificados del sistema: en un centro o una empresa puede haber alguno propio.
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(crypto())
        .build();
    let mut config = Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        // Una redirección podría llevarse la clave a otro sitio.
        .max_redirects(0)
        .user_agent("posy-ai")
        .timeout_resolve(Some(Duration::from_secs(15)))
        .timeout_connect(Some(Duration::from_secs(15)))
        // Sin que llegue nada. Un modelo local puede tardar minutos en cargar y leer.
        .timeout_per_read(Some(Duration::from_secs(if account.is_local() { 600 } else { 180 })));
    if account.is_local() {
        config = config.proxy(None);
    }
    Agent::new_with_config(config.build())
}

/// La cabecera de la clave, que no es la misma en todos.
fn headers(account: &Account) -> Vec<(&'static str, String)> {
    let key = account.key.as_ref().map(|key| key.reveal().to_string());
    match account.service {
        Service::Anthropic => key.map(|key| ("x-api-key", key)).into_iter().chain([("anthropic-version", anthropic::VERSION.into())]).collect(),
        _ => key.map(|key| ("authorization", format!("Bearer {key}"))).into_iter().collect(),
    }
}

/// Lo que no es una respuesta buena, en un error.
fn check(account: &Account, mut response: Response<Body>) -> Result<Response<Body>, Error> {
    let status = response.status().as_u16();
    if status == 200 {
        return Ok(response);
    }
    let wait = response.headers().get(RETRY_AFTER).and_then(|wait| wait.to_str().ok()?.parse().ok()).map(Duration::from_secs);
    let body = response.body_mut().with_config().limit(64 << 10).lossy_utf8(true).read_to_string().unwrap_or_default();
    Err(if (300..400).contains(&status) { Error::Model } else { Error::from_status(status, &body, wait, account.key.as_ref()) })
}

/// Empieza una respuesta en otro hilo. `run` se llama desde ese hilo: la app lleva cada suceso al de la
/// interfaz.
pub fn start(account: Account, request: Request, run: impl Fn(Event) + Send + 'static) -> Running {
    let agent = agent(&account);
    let cancelled = Arc::new(AtomicBool::new(false));
    let running = Running { agent: Some(agent.clone()), cancelled: cancelled.clone() };
    std::thread::spawn(move || {
        let tell = |event| {
            if !cancelled.load(Ordering::SeqCst) {
                run(event);
            }
        };
        let result = talk(&agent, &account, &request, |more| tell(Event::Text(more)));
        tell(Event::Done(result));
    });
    running
}

fn talk(agent: &Agent, account: &Account, request: &Request, tell: impl Fn(String)) -> Result<Reply, Error> {
    if account.is_exposed() {
        return Err(Error::Exposed);
    }
    let (path, body) = match account.service {
        Service::Anthropic => ("messages", anthropic::body(account, request)),
        _ => ("chat/completions", openai::body(account, request)),
    };
    let mut call = agent.post(format!("{}/{path}", account.base)).header("content-type", "application/json").header("accept", "text/event-stream");
    for (name, value) in headers(account) {
        call = call.header(name, value);
    }
    let response = call.send(body.to_string()).map_err(|error| Error::from_net(&error, account))?;
    let response = check(account, response)?;
    let from = BufReader::new(response.into_body().into_reader());
    match account.service {
        Service::Anthropic => read(from, anthropic::Blocks::new(account), tell),
        _ => read(from, openai::Chunks::new(account), tell),
    }
}

fn read(mut from: impl std::io::BufRead, mut reader: impl Reader, tell: impl Fn(String)) -> Result<Reply, Error> {
    // Lo que no acaba nunca también es un fallo.
    const MOST: usize = 16 << 20;
    let mut total = 0;
    loop {
        match sse::next(&mut from) {
            Ok(Some(data)) => {
                total += data.len();
                if total > MOST {
                    return Err(Error::Broken);
                }
                let more = reader.read(&data)?;
                if !more.is_empty() {
                    tell(more);
                }
            }
            Ok(None) => return reader.finish(),
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => return Err(Error::Timeout),
            Err(_) => return Err(Error::Broken),
        }
    }
}

/// Los modelos de la cuenta. Sirve también para comprobar la clave. Bloquea: hay que llamarla en otro hilo.
pub fn models(account: &Account) -> Result<Vec<Model>, Error> {
    if account.is_exposed() {
        return Err(Error::Exposed);
    }
    let page = if account.service == Service::Anthropic { "models?limit=1000" } else { "models" };
    let mut call = agent(account).get(format!("{}/{page}", account.base)).config().timeout_global(Some(Duration::from_secs(30))).build();
    for (name, value) in headers(account) {
        call = call.header(name, value);
    }
    let response = call.call().map_err(|error| Error::from_net(&error, account))?;
    let text = check(account, response)?.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|_| Error::Broken)?;
    let list: Value = serde_json::from_str(&text).map_err(|_| Error::Broken)?;
    // Ollama sin ningún modelo contesta `null`.
    let list = list.get("data").ok_or(Error::Model)?.as_array().cloned().unwrap_or_default();
    let mut models: Vec<Model> = list.iter().filter_map(|model| listed(account.service, model)).collect();
    models.dedup_by(|a, b| a.id == b.id);
    // Anthropic ya los da con el más nuevo delante.
    if account.service != Service::Anthropic {
        models.sort_by_key(|model| model.name.to_lowercase());
        models.dedup_by(|a, b| a.id == b.id);
    }
    Ok(models)
}

/// Con cuál empezar: el de tamaño medio más nuevo. El usuario puede elegir otro.
pub fn preferred(service: Service, models: &[Model]) -> Option<&Model> {
    /// «gemini-3.8-flash» con `gemini-` y `-flash` es la 3.8.
    fn version(id: &str, before: &str, after: &str) -> Option<(u32, u32)> {
        let number = id.strip_prefix(before)?.strip_suffix(after)?;
        let (major, minor) = number.split_once('.').unwrap_or((number, "0"));
        Some((major.parse().ok()?, minor.parse().ok()?))
    }
    let newest = |before, after| models.iter().filter_map(|model| Some((version(&model.id, before, after)?, model))).max_by_key(|(version, _)| *version).map(|(_, model)| model);
    let found = match service {
        // Vienen con el más nuevo delante.
        Service::Anthropic => models.iter().find(|model| model.id.contains("sonnet")),
        Service::Google => newest("gemini-", "-flash"),
        Service::Mistral => models.iter().find(|model| model.id == "mistral-medium-latest"),
        Service::OpenAi => newest("gpt-", ""),
        Service::Ollama | Service::Other => None,
    };
    found.or(models.first())
}

/// Solo los que conversan: los servicios grandes mezclan los de voz, imagen y búsqueda.
fn listed(service: Service, model: &Value) -> Option<Model> {
    let id = model["id"].as_str()?;
    let id = id.strip_prefix("models/").unwrap_or(id);
    const NOT_CHAT: [&str; 17] =
        ["embed", "whisper", "tts", "audio", "realtime", "transcribe", "dall-e", "image", "moderation", "davinci", "babbage", "sora", "veo", "imagen", "aqa", "ocr", "live"];
    let chats = match service {
        Service::Google | Service::OpenAi | Service::Mistral => {
            !id.to_lowercase().split(['-', '.', '_', ':']).any(|part| NOT_CHAT.iter().any(|no| part.starts_with(no))) && !id.contains("dall-e")
        }
        _ => true,
    };
    // Mistral lo dice.
    let chats = chats && model["capabilities"]["completion_chat"] != false;
    chats.then(|| Model { id: id.into(), name: model["display_name"].as_str().unwrap_or(id).into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_model() {
        let of = |service, ids: &[&str]| {
            let models: Vec<_> = ids.iter().map(|id| Model { id: id.to_string(), name: String::new() }).collect();
            preferred(service, &models).map(|model| model.id.clone()).unwrap_or_default()
        };
        assert_eq!(of(Service::Google, &["gemini-3.8-flash-lite", "gemini-3.8-flash", "gemini-3.10-flash", "gemini-4-pro"]), "gemini-3.10-flash");
        assert_eq!(of(Service::OpenAi, &["chatgpt-4o-latest", "gpt-4o", "gpt-5", "gpt-5.1", "gpt-5.1-mini"]), "gpt-5.1");
        assert_eq!(of(Service::Anthropic, &["claude-opus-5-6", "claude-sonnet-5-6", "claude-sonnet-5"]), "claude-sonnet-5-6");
        assert_eq!(of(Service::Mistral, &["a"]), "a");
        assert_eq!(of(Service::Ollama, &[]), "");
    }

    #[test]
    fn only_models_that_chat() {
        let id = |service, id: &str| listed(service, &serde_json::json!({ "id": id })).map(|model| model.id);
        assert_eq!(id(Service::Google, "models/gemini-3.8-flash"), Some("gemini-3.8-flash".into()));
        for no in ["text-embedding-3-small", "gpt-image-1", "dall-e-3", "tts-1", "gpt-4o-realtime-preview", "omni-moderation-latest"] {
            assert_eq!(id(Service::OpenAi, no), None, "{no}");
        }
        assert_eq!(id(Service::OpenAi, "gpt-5"), Some("gpt-5".into()));
        assert_eq!(id(Service::Ollama, "embed-o-no"), Some("embed-o-no".into()));
        assert_eq!(listed(Service::Mistral, &serde_json::json!({ "id": "x", "capabilities": { "completion_chat": false } })), None);
    }
}
