use serde_json::Value;

use crate::{Error, Service};

/// Algo que el modelo puede pedir, como proponer un cambio en el documento.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    /// Letras sin acentos, números, `_` y `-`.
    pub name: String,
    pub description: String,
    /// Un objeto en JSON Schema.
    pub schema: Value,
}

/// Una petición del modelo. Viene de fuera: la app comprueba lo que trae antes de hacer nada.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    /// Siempre un objeto.
    pub input: Value,
}

/// Lo que se contesta a una petición.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// El de la petición.
    pub id: String,
    pub text: String,
    pub failed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    User(String),
    Assistant(Answer),
    /// Uno por cada petición del mensaje anterior, todos juntos.
    Outcomes(Vec<Outcome>),
}

/// Lo que ha dicho el modelo, para devolvérselo en el mensaje siguiente.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub text: String,
    pub calls: Vec<Call>,
    /// Tal como llegó, y de quién. Algunos firman lo que piensan y lo piden de vuelta sin cambios.
    pub(crate) raw: Option<(Service, Value)>,
}

impl Answer {
    /// Una respuesta a medias, o escrita por la app.
    pub fn new(text: &str) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Request {
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<Tool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    End,
    /// Espera que se atiendan sus peticiones.
    Calls,
    /// Se ha quedado a medias por larga.
    Length,
    /// El servicio no ha querido contestar.
    Refused,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// Con sus peticiones solo si `stop` es `Calls`.
    pub answer: Answer,
    pub stop: Stop,
}

#[derive(Debug)]
pub enum Event {
    /// Lo siguiente del texto.
    Text(String),
    /// Siempre el último, y nunca después de cancelar.
    Done(Result<Reply, Error>),
}

/// Lo que va entendiendo cada formato.
pub(crate) trait Reader {
    /// Un trozo de la respuesta. Devuelve el texto nuevo.
    fn read(&mut self, data: &str) -> Result<String, Error>;
    /// Ya no llega nada más.
    fn finish(self) -> Result<Reply, Error>;
}

/// Los argumentos de una petición llegan como texto, y vacíos si no tiene ninguno.
pub(crate) fn input(text: &str) -> Result<Value, Error> {
    if text.trim().is_empty() {
        return Ok(Value::Object(Default::default()));
    }
    serde_json::from_str(text).ok().filter(Value::is_object).ok_or(Error::Broken)
}
