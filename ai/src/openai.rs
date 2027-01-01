//! El formato de Chat Completions, que también entienden Google, Mistral y Ollama.
use serde_json::{Value, json};

use crate::{
    Account, Answer, Call, Error, Key, Message, Reply, Request, Service, Stop, sse,
    talk::{Reader, input},
};

pub(crate) fn body(account: &Account, request: &Request) -> Value {
    let mut messages = Vec::new();
    if !request.system.is_empty() {
        messages.push(json!({ "role": "system", "content": request.system }));
    }
    for message in &request.messages {
        match message {
            Message::User(text) => {
                // Mistral y los modelos que siguen su plantilla no admiten al usuario justo después de un resultado.
                let strict = !matches!(account.service, Service::OpenAi | Service::Google);
                if strict && messages.last().is_some_and(|last| last["role"] == "tool") {
                    messages.push(json!({ "role": "assistant", "content": "OK." }));
                }
                messages.push(json!({ "role": "user", "content": text }));
            }
            Message::Assistant(answer) => messages.push(said(account.service, answer)),
            Message::Outcomes(outcomes) => messages.extend(outcomes.iter().map(|outcome| {
                // Este formato no tiene otra manera de decir que ha fallado.
                let text = if outcome.failed { format!("Error: {}", outcome.text) } else { outcome.text.clone() };
                json!({ "role": "tool", "tool_call_id": outcome.id, "content": text })
            })),
        }
    }
    let mut body = json!({ "model": account.model, "messages": messages, "stream": true });
    if !request.tools.is_empty() {
        let tool = |tool: &crate::Tool| json!({ "type": "function", "function": { "name": tool.name, "description": tool.description, "parameters": tool.schema } });
        body["tools"] = request.tools.iter().map(tool).collect();
    }
    body
}

fn said(service: Service, answer: &Answer) -> Value {
    if let Some((from, raw)) = &answer.raw
        && *from == service
    {
        return raw.clone();
    }
    let mut message = json!({ "role": "assistant", "content": answer.text });
    if !answer.calls.is_empty() {
        let call = |call: &Call| json!({ "id": call.id, "type": "function", "function": { "name": call.name, "arguments": call.input.to_string() } });
        message["tool_calls"] = answer.calls.iter().map(call).collect();
    }
    message
}

pub(crate) struct Chunks {
    service: Service,
    key: Option<Key>,
    text: String,
    refusal: String,
    calls: Vec<Value>,
    stop: Option<String>,
}

impl Chunks {
    pub(crate) fn new(account: &Account) -> Self {
        Self { service: account.service, key: account.key.clone(), text: String::new(), refusal: String::new(), calls: Vec::new(), stop: None }
    }

    fn call(&mut self, part: &Value) -> Result<(), Error> {
        // Google y algunos servidores mandan cada petición entera y sin número, y otros repiten el 0.
        let new_id = part["id"].as_str().filter(|id| !id.is_empty());
        let named = |call: &Value| new_id.is_some_and(|id| call["id"] == id);
        let at = match part["index"].as_u64() {
            Some(index) => self.calls.iter().position(|call| call["index"] == index && (new_id.is_none() || named(call))),
            None if new_id.is_some() => self.calls.iter().position(named),
            None => self.calls.len().checked_sub(1),
        };
        let call = match at {
            Some(at) => &mut self.calls[at],
            None if self.calls.len() < 64 => {
                self.calls.push(json!({ "index": part["index"], "id": new_id.unwrap_or_default(), "type": "function", "function": { "name": "", "arguments": "" } }));
                self.calls.last_mut().ok_or(Error::Broken)?
            }
            None => return Err(Error::Broken),
        };
        if let Some(name) = part["function"]["name"].as_str().filter(|name| !name.is_empty()) {
            call["function"]["name"] = name.into();
        }
        match &part["function"]["arguments"] {
            Value::String(more) => {
                let old = call["function"]["arguments"].as_str().unwrap_or_default();
                call["function"]["arguments"] = format!("{old}{more}").into();
            }
            whole @ Value::Object(_) => call["function"]["arguments"] = whole.to_string().into(),
            _ => {}
        }
        // Google pone aquí su firma.
        if part["extra_content"].is_object() {
            call["extra_content"] = part["extra_content"].clone();
        }
        Ok(())
    }
}

impl Reader for Chunks {
    fn read(&mut self, data: &str) -> Result<String, Error> {
        if data.trim() == "[DONE]" {
            return Ok(String::new());
        }
        let chunk = sse::json(data)?;
        if let Some(error) = chunk.get("error").filter(|error| !error.is_null()) {
            return Err(Error::from_stream(error, self.key.as_ref()));
        }
        // El último trozo puede traer solo el consumo.
        let choice = &chunk["choices"][0];
        let delta = &choice["delta"];
        let more = match &delta["content"] {
            Value::String(text) => text.clone(),
            // Mistral, cuando piensa, manda una lista de partes: lo pensado no se enseña.
            Value::Array(parts) => parts.iter().filter(|part| part["type"] == "text").filter_map(|part| part["text"].as_str()).collect(),
            _ => String::new(),
        };
        self.text.push_str(&more);
        self.refusal.push_str(delta["refusal"].as_str().unwrap_or_default());
        for part in delta["tool_calls"].as_array().into_iter().flatten() {
            self.call(part)?;
        }
        if let Some(stop) = choice["finish_reason"].as_str() {
            self.stop = Some(stop.into());
        }
        Ok(more)
    }

    fn finish(mut self) -> Result<Reply, Error> {
        let stop = match self.stop.as_deref() {
            // Sin motivo, se ha cortado.
            None => return Err(Error::Broken),
            Some("length" | "model_length") => Stop::Length,
            Some("content_filter") => Stop::Refused,
            Some("error") => return Err(Error::Broken),
            _ if !self.refusal.is_empty() => Stop::Refused,
            // Ollama y otros dicen «stop» también con peticiones.
            Some(_) if !self.calls.is_empty() => Stop::Calls,
            Some(_) => Stop::End,
        };
        if stop != Stop::Calls {
            self.calls.clear();
        }
        if self.text.is_empty() {
            self.text = self.refusal;
        }
        let mut raw = json!({ "role": "assistant", "content": self.text });
        let mut calls = Vec::new();
        for (i, call) in self.calls.iter_mut().enumerate() {
            if call["id"] == "" {
                call["id"] = format!("call_{i}").into();
            }
            if let Some(call) = call.as_object_mut() {
                call.remove("index");
            }
            let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
            let input = input(&text(&call["function"]["arguments"]))?;
            call["function"]["arguments"] = input.to_string().into();
            calls.push(Call { id: text(&call["id"]), name: text(&call["function"]["name"]), input });
        }
        if !calls.is_empty() {
            raw["tool_calls"] = self.calls.into();
        }
        Ok(Reply { answer: Answer { text: self.text, calls, raw: Some((self.service, raw)) }, stop })
    }
}
