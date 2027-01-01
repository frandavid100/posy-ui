//! El formato de Messages, el de Anthropic.
use serde_json::{Value, json};

use crate::{
    Account, Answer, Call, Error, Key, Message, Reply, Request, Service, Stop, sse,
    talk::{Reader, input},
};

pub(crate) const VERSION: &str = "2026-10-21";
/// Incluye lo que piensa, que no se ve. Todos los modelos actuales llegan.
const LONGEST: u32 = 32_000;

pub(crate) fn body(account: &Account, request: &Request) -> Value {
    let message = |message: &Message| match message {
        Message::User(text) => json!({ "role": "user", "content": text }),
        Message::Assistant(answer) => json!({ "role": "assistant", "content": said(answer) }),
        Message::Outcomes(outcomes) => {
            let one = |outcome: &crate::Outcome| json!({ "type": "tool_result", "tool_use_id": outcome.id, "content": outcome.text, "is_error": outcome.failed });
            json!({ "role": "user", "content": outcomes.iter().map(one).collect::<Vec<_>>() })
        }
    };
    let messages: Vec<Value> = request.messages.iter().map(message).collect();
    let mut body = json!({ "model": account.model, "max_tokens": LONGEST, "messages": messages, "stream": true });
    if !request.system.is_empty() {
        body["system"] = request.system.as_str().into();
    }
    if !request.tools.is_empty() {
        let tool = |tool: &crate::Tool| json!({ "name": tool.name, "description": tool.description, "input_schema": tool.schema });
        body["tools"] = request.tools.iter().map(tool).collect();
    }
    body
}

fn said(answer: &Answer) -> Value {
    if let Some((Service::Anthropic, raw)) = &answer.raw {
        return raw.clone();
    }
    let mut blocks = Vec::new();
    // No admite un texto vacío.
    if !answer.text.trim().is_empty() {
        blocks.push(json!({ "type": "text", "text": answer.text }));
    }
    blocks.extend(answer.calls.iter().map(|call| json!({ "type": "tool_use", "id": call.id, "name": call.name, "input": call.input })));
    blocks.into()
}

pub(crate) struct Blocks {
    key: Option<Key>,
    /// Cada bloque, tal como hay que devolverlo.
    blocks: Vec<Value>,
    /// Los argumentos de la petición que está llegando.
    input: String,
    stop: Option<String>,
    ended: bool,
}

impl Blocks {
    pub(crate) fn new(account: &Account) -> Self {
        Self { key: account.key.clone(), blocks: Vec::new(), input: String::new(), stop: None, ended: false }
    }
}

/// Añade a un texto de un bloque, aunque aún no esté.
fn push(block: &mut Value, name: &str, more: &Value) {
    let old = block[name].as_str().unwrap_or_default();
    block[name] = format!("{old}{}", more.as_str().unwrap_or_default()).into();
}

impl Reader for Blocks {
    fn read(&mut self, data: &str) -> Result<String, Error> {
        let event = sse::json(data)?;
        match event["type"].as_str().unwrap_or_default() {
            "content_block_start" => {
                let block = event["content_block"].clone();
                let text = if block["type"] == "text" { block["text"].as_str().unwrap_or_default().into() } else { String::new() };
                if !block.is_object() {
                    return Err(Error::Broken);
                }
                self.blocks.push(block);
                self.input.clear();
                return Ok(text);
            }
            "content_block_delta" => {
                let delta = &event["delta"];
                let block = self.blocks.last_mut().ok_or(Error::Broken)?;
                match delta["type"].as_str().unwrap_or_default() {
                    "text_delta" => {
                        push(block, "text", &delta["text"]);
                        return Ok(delta["text"].as_str().unwrap_or_default().into());
                    }
                    "thinking_delta" => push(block, "thinking", &delta["thinking"]),
                    "signature_delta" => push(block, "signature", &delta["signature"]),
                    "input_json_delta" => self.input.push_str(delta["partial_json"].as_str().unwrap_or_default()),
                    _ => {}
                }
            }
            "content_block_stop" if !self.input.is_empty() => {
                // Cortada por larga no es un error: la petición no se usa.
                let input = input(&std::mem::take(&mut self.input)).unwrap_or(Value::Null);
                self.blocks.last_mut().ok_or(Error::Broken)?["input"] = input;
            }
            "message_delta" => {
                if let Some(stop) = event["delta"]["stop_reason"].as_str() {
                    self.stop = Some(stop.into());
                }
            }
            "message_stop" => self.ended = true,
            "error" => return Err(Error::from_stream(&event["error"], self.key.as_ref())),
            _ => {}
        }
        Ok(String::new())
    }

    fn finish(mut self) -> Result<Reply, Error> {
        let stop = match self.stop.as_deref() {
            _ if !self.ended => return Err(Error::Broken),
            Some("tool_use") => Stop::Calls,
            Some("max_tokens" | "model_context_window_exceeded") => Stop::Length,
            Some("refusal") => Stop::Refused,
            Some("end_turn" | "stop_sequence") => Stop::End,
            _ => return Err(Error::Broken),
        };
        if stop != Stop::Calls {
            // Una petición sin contestar haría fallar el mensaje siguiente.
            self.blocks.retain(|block| block["type"] != "tool_use");
        }
        let (mut text, mut calls) = (String::new(), Vec::new());
        for block in &self.blocks {
            let field = |name: &str| block[name].as_str().unwrap_or_default().to_string();
            match block["type"].as_str().unwrap_or_default() {
                "text" => text.push_str(&field("text")),
                "tool_use" if block["input"].is_object() => calls.push(Call { id: field("id"), name: field("name"), input: block["input"].clone() }),
                "tool_use" => return Err(Error::Broken),
                _ => {}
            }
        }
        // Un texto vacío, que llega a veces, no se puede devolver.
        self.blocks.retain(|block| block["type"] != "text" || !block["text"].as_str().unwrap_or_default().trim().is_empty());
        let raw = (!self.blocks.is_empty()).then(|| (Service::Anthropic, self.blocks.into()));
        Ok(Reply { answer: Answer { text, calls, raw }, stop })
    }
}
