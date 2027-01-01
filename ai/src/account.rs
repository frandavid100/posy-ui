use std::fmt;

/// Con quién se habla. El orden es el de la lista de ajustes: alfabético, y al final lo que no es un
/// servicio concreto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Service {
    Anthropic,
    Google,
    Mistral,
    OpenAi,
    /// Modelos en este equipo.
    Ollama,
    /// Cualquiera que entienda el formato de OpenAI, con la dirección que ponga el usuario.
    Other,
}

impl Service {
    pub const ALL: [Self; 6] = [Self::Anthropic, Self::Google, Self::Mistral, Self::OpenAi, Self::Ollama, Self::Other];

    /// Para guardarlo. No cambia nunca.
    pub fn id(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Google => "google",
            Self::Mistral => "mistral",
            Self::OpenAi => "openai",
            Self::Ollama => "ollama",
            Self::Other => "other",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.id() == id)
    }

    /// El nombre propio. `Other` no tiene: lo pone la app, traducido.
    pub fn name(self) -> &'static str {
        match self {
            Self::Anthropic => "Anthropic",
            Self::Google => "Google",
            Self::Mistral => "Mistral",
            Self::OpenAi => "OpenAI",
            Self::Ollama => "Ollama",
            Self::Other => "",
        }
    }

    /// La dirección de siempre. Vacía en `Other`.
    pub fn base(self) -> &'static str {
        match self {
            Self::Anthropic => "https://api.anthropic.com/v1",
            Self::Google => "https://generativelanguage.googleapis.com/v1beta/openai",
            Self::Mistral => "https://api.mistral.ai/v1",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Ollama => "http://127.0.0.1:11434/v1",
            Self::Other => "",
        }
    }

    /// Dónde se consigue una clave.
    pub fn key_page(self) -> Option<&'static str> {
        match self {
            Self::Anthropic => Some("https://platform.claude.com/settings/keys"),
            Self::Google => Some("https://aistudio.google.com/apikey"),
            Self::Mistral => Some("https://console.mistral.ai/api-keys"),
            Self::OpenAi => Some("https://platform.openai.com/api-keys"),
            Self::Ollama | Self::Other => None,
        }
    }

    /// Sin clave no funciona. En `Other` puede hacer falta o no.
    pub fn needs_key(self) -> bool {
        self.key_page().is_some()
    }
}

/// Una clave. No se escribe nunca en registros ni en mensajes.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    /// Quita los espacios y saltos de línea que se cuelan al pegar. `None` si no queda nada, o si
    /// lleva algo que no puede ir en una cabecera.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        (!text.is_empty() && text.bytes().all(|b| b.is_ascii_graphic())).then(|| Self(text.into()))
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

/// Lo que ha configurado el usuario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub service: Service,
    /// Sin la barra final.
    pub base: String,
    pub model: String,
    pub key: Option<Key>,
}

impl Account {
    pub fn new(service: Service) -> Self {
        Self { service, base: service.base().into(), model: String::new(), key: None }
    }

    pub fn model(mut self, model: &str) -> Self {
        self.model = model.trim().into();
        self
    }

    /// Para `Other`, o para un Ollama en otra dirección. Sin `http://` ni `https://` se pone el que
    /// corresponde: sin cifrar solo en este equipo.
    pub fn base(mut self, base: &str) -> Self {
        let base = base.trim().trim_end_matches('/');
        let base = base.strip_suffix("/chat/completions").unwrap_or(base);
        self.base = if base.is_empty() || base.contains("://") {
            base.into()
        } else if is_loopback(host(base)) {
            format!("http://{base}")
        } else {
            format!("https://{base}")
        };
        self
    }

    pub fn key(mut self, key: Option<Key>) -> Self {
        self.key = key;
        self
    }

    /// La conexión es con este equipo. Lo decide la dirección, no el servicio: un Ollama puede estar en otro.
    pub fn is_local(&self) -> bool {
        is_loopback(host(self.base.split_once("://").map_or(self.base.as_str(), |(_, rest)| rest)))
    }

    /// Nada sale de este equipo. Los modelos «cloud» de Ollama se piden al programa de aquí, que lo
    /// reenvía todo fuera.
    pub fn stays_here(&self) -> bool {
        matches!(self.service, Service::Ollama | Service::Other) && self.is_local() && !self.model.ends_with("cloud")
    }

    /// Está todo lo necesario para empezar.
    pub fn is_ready(&self) -> bool {
        !self.base.is_empty() && !self.model.is_empty() && (self.key.is_some() || !self.service.needs_key())
    }

    /// Se mandaría sin cifrar la clave, o lo escrito a un servicio de internet.
    pub(crate) fn is_exposed(&self) -> bool {
        !self.base.starts_with("https://") && !self.is_local() && (self.key.is_some() || self.service.needs_key())
    }

    /// Para guardarlo en los ajustes de la app. Sin la clave, que va en el llavero.
    pub fn save(&self) -> String {
        let base = if self.base == self.service.base() { "" } else { &self.base };
        serde_json::json!({ "service": self.service.id(), "base": base, "model": self.model }).to_string()
    }

    /// Lo contrario de `save`. `None` si no se entiende o está vacío: la IA sigue apagada.
    pub fn load(saved: &str) -> Option<Self> {
        let saved: serde_json::Value = serde_json::from_str(saved).ok()?;
        let text = |name: &str| saved[name].as_str().unwrap_or_default();
        let account = Self::new(Service::from_id(text("service"))?).model(text("model"));
        Some(if text("base").is_empty() { account } else { account.base(text("base")) })
    }
}

/// El nombre del equipo de `nombre:puerto/ruta`, sin usuario.
fn host(rest: &str) -> &str {
    let place = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let place = place.rsplit_once('@').map_or(place, |(_, place)| place);
    match place.strip_prefix('[') {
        Some(six) => six.split(']').next().unwrap_or_default(),
        None => place.split(':').next().unwrap_or_default(),
    }
}

fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        let key = Key::new("  sk-123\n").unwrap();
        assert_eq!(key.reveal(), "sk-123");
        assert_eq!(format!("{key:?}"), "Key(…)");
        assert!(!format!("{:?}", Account::new(Service::OpenAi).key(Some(key))).contains("123"));
        for bad in ["", " \n", "a b", "a\r\nX-Otra: 1", "ñ"] {
            assert_eq!(Key::new(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn addresses() {
        let other = |base: &str| Account::new(Service::Other).base(base);
        assert_eq!(other("localhost:8080/v1/").base, "http://localhost:8080/v1");
        assert_eq!(other("ia.example.com/v1/chat/completions").base, "https://ia.example.com/v1");
        for local in ["localhost:1", "http://127.0.0.1/v1", "http://[::1]:80/v1", "127.3.2.1"] {
            assert!(other(local).is_local(), "{local}");
        }
        // No basta con que lo parezca.
        for remote in ["http://localhost.example.com", "http://localhost@example.com/", "http://192.168.1.4:11434", "http://127.0.0.1.example.com", "https://example.com/localhost"]
        {
            assert!(!other(remote).is_local(), "{remote}");
        }
        let key = Key::new("k");
        assert!(other("http://example.com").key(key.clone()).is_exposed());
        assert!(!other("http://192.168.1.4:11434").is_exposed(), "en la red de casa y sin clave, sí");
        assert!(!other("http://localhost").key(key.clone()).is_exposed());
        assert!(!Account::new(Service::OpenAi).key(key).is_exposed());
    }

    #[test]
    fn saved_without_the_key() {
        let account = Account::new(Service::Mistral).model("m").key(Key::new("secreta"));
        assert!(!account.save().contains("secreta"));
        assert_eq!(Account::load(&account.save()), Some(account.key(None)));
        let moved = Account::new(Service::Ollama).base("http://10.0.0.2:11434/v1").model("a");
        assert_eq!(Account::load(&moved.save()), Some(moved));
        for nothing in ["", "{}", "null", r#"{"service":"otro"}"#] {
            assert_eq!(Account::load(nothing), None);
        }
    }

    #[test]
    fn ready() {
        assert!(!Account::new(Service::Anthropic).model("m").is_ready());
        assert!(Account::new(Service::Anthropic).model("m").key(Key::new("k")).is_ready());
        assert!(Account::new(Service::Ollama).model("m").is_ready());
        assert!(!Account::new(Service::Other).model("m").is_ready());
    }
}
