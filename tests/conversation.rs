//! La conversación entera, con un servidor simulado en este equipo.
mod common;

use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    rc::Rc,
    sync::mpsc,
    time::Duration,
};

use common::{button, find, settle};
use gtk::prelude::*;
use posy_ui::{
    Assistant,
    assistant::{Decision, Proposal},
    conversation::{
        Answered, Conversation, Document,
        posy_ai::{Account, Call, Service, Tool},
    },
};
use serde_json::{Value, json};

/// Contesta con cada respuesta, por orden. Una vacía deja la conexión abierta tras un «Half».
fn serve(answers: Vec<Value>) -> (String, mpsc::Receiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tell, asked) = mpsc::channel();
    std::thread::spawn(move || {
        let mut open = vec![];
        for answer in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut from = BufReader::new(stream.try_clone().unwrap());
            let mut size = 0;
            loop {
                let mut line = String::new();
                from.read_line(&mut line).unwrap();
                if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                    size = value.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; size];
            from.read_exact(&mut body).unwrap();
            tell.send(serde_json::from_slice(&body).unwrap()).unwrap();
            let chunk = |delta: &Value, stop: Value| format!("data: {}\n\n", json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": stop }] }));
            if let Some(status) = answer.as_str() {
                write!(stream, "HTTP/1.1 {status}\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}").unwrap();
                continue;
            }
            write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").unwrap();
            if answer.is_null() {
                write!(stream, "{}", chunk(&json!({ "content": "Half" }), Value::Null)).unwrap();
                open.push(stream);
                continue;
            }
            let stop = if answer["tool_calls"].is_array() { "tool_calls" } else { "stop" };
            write!(stream, "{}{}data: [DONE]\n\n", chunk(&answer, Value::Null), chunk(&json!({}), stop.into())).unwrap();
        }
    });
    (base, asked)
}

fn calls(list: &[(&str, &str, Value)]) -> Value {
    let calls =
        list.iter().enumerate().map(|(i, (id, name, input))| json!({ "index": i, "id": id, "type": "function", "function": { "name": name, "arguments": input.to_string() } }));
    json!({ "tool_calls": calls.collect::<Vec<_>>() })
}

struct Doc(Rc<RefCell<Vec<String>>>);

impl Document for Doc {
    fn system(&self) -> String {
        "Be brief.".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool { name: "replace".into(), description: "Propose a change.".into(), schema: json!({ "type": "object" }) }]
    }
    fn read(&self, scope: usize) -> String {
        ["", "Document: one"][scope].into()
    }
    fn suggestion(&self, at: usize) -> String {
        format!("Suggestion {at}")
    }
    fn answer(&self, call: &Call) -> Result<Answered, String> {
        match (call.name.as_str(), call.input["text"].as_str()) {
            ("replace", Some(text)) => Ok(Answered::Proposal(Proposal { id: text.into(), title: format!("New {text}"), ..Default::default() })),
            ("look", _) => Ok(Answered::Text("Sheet 2 is empty".into())),
            _ => Err("text is missing".into()),
        }
    }
    fn accept(&self, id: &str) -> bool {
        self.0.borrow_mut().push(format!("accept {id}"));
        id != "old"
    }
    fn discard(&self, id: &str) {
        self.0.borrow_mut().push(format!("discard {id}"));
    }
    fn go(&self, id: &str) {
        self.0.borrow_mut().push(format!("go {id}"));
    }
}

fn sees(chat: &Assistant, text: &str) -> bool {
    find(chat.root.upcast_ref(), &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains(text))).is_some()
}

/// La de un cambio sin contestar: las demás están ocultas.
fn option(root: &gtk::Box, text: &str) -> gtk::Button {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::Button>() && w.first_child().and_downcast::<gtk::Label>().is_some_and(|l| l.label() == text)).and_downcast().unwrap()
}

#[test]
fn conversation() {
    unsafe { std::env::set_var("LANGUAGE", "en") };
    adw::init().unwrap();
    let (base, asked) = serve(vec![
        // Mira algo, se equivoca, y con las respuestas propone dos cambios.
        calls(&[("1", "look", json!({})), ("2", "replace", json!({}))]),
        calls(&[("3", "replace", json!({ "text": "a" })), ("4", "replace", json!({ "text": "old" })), ("5", "replace", json!({ "text": "c" }))]),
        json!({ "content": "Done **now**" }),
        "401 Unauthorized".into(),
        // Tres veces saturado antes de decirlo, y al reintentar, una.
        "503 Busy".into(),
        "503 Busy".into(),
        "503 Busy".into(),
        "503 Busy".into(),
        json!({ "content": "Back" }),
        Value::Null,
        json!({ "content": "Last" }),
        json!({ "content": "Again" }),
    ]);
    let asked = || {
        let end = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            match asked.try_recv() {
                Ok(body) => return body["messages"].as_array().unwrap().clone(),
                Err(_) if std::time::Instant::now() < end => settle(),
                Err(_) => panic!("no ha pedido nada"),
            }
        }
    };
    let chat = Rc::new(Assistant::new(&["Selection", "Document"]));
    let window = gtk::Window::builder().child(&chat.root).default_width(240).default_height(600).build();
    window.present();
    let log = Rc::new(RefCell::new(vec![]));
    let account = Account::new(Service::Ollama).base(&base).model("m");
    let conversation = Conversation::new(&chat, account.clone(), Doc(log.clone()));
    let told = Rc::new(std::cell::Cell::new(0));
    let count = told.clone();
    conversation.connect_changed(move || count.set(count.get() + 1));
    settle();
    assert!(sees(&chat, "Nothing leaves this computer."));
    conversation.set_account(account.clone().model("big-cloud"));
    assert!(sees(&chat, "is sent to Ollama"));
    conversation.set_account(account);
    let view: gtk::TextView = find(chat.root.upcast_ref(), &|w| w.is::<gtk::TextView>()).and_downcast().unwrap();
    let send = |said: &str| {
        view.buffer().set_text(said);
        find(chat.root.upcast_ref(), &|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t == "Send")).and_downcast::<gtk::Button>().unwrap().emit_clicked();
        settle();
    };
    let user = |text: &str| json!({ "role": "user", "content": text });

    chat.set_scope(1);
    send("Hi");
    assert_eq!(asked(), [json!({ "role": "system", "content": "Be brief." }), user("Document: one\n\nHi")]);
    let second = asked();
    assert_eq!(second[3], json!({ "role": "tool", "tool_call_id": "1", "content": "Sheet 2 is empty" }));
    assert_eq!(second[4], json!({ "role": "tool", "tool_call_id": "2", "content": "Error: text is missing" }));

    // Nada sigue hasta la próxima pregunta, que lleva lo que se ha decidido.
    assert!(sees(&chat, "New a") && sees(&chat, "New old"));
    for _ in 0..2 {
        option(&chat.root, "Accept").emit_clicked();
    }
    assert_eq!(log.take(), ["accept a", "accept old", "discard old"]);
    assert!(sees(&chat, "Accepted") && sees(&chat, "The document has changed"));
    conversation.decide("a", None);
    conversation.decide("a", Some(Decision::Discarded));
    send("And?");
    let third = asked();
    let said = |at: usize| third[at]["content"].as_str().unwrap().to_string();
    assert!(said(6).contains("discarded") && said(7).contains("not applied") && said(8).contains("not accepted or discarded"), "{third:?}");
    assert_eq!(third[9..], [json!({ "role": "assistant", "content": "OK." }), user("And?")], "repite el documento, o va tras un resultado");
    assert!(sees(&chat, "Done now"));

    // Sin la clave buena no se repite, y la pregunta sin respuesta no se queda en medio.
    send("Key");
    asked();
    assert!(sees(&chat, "Ollama does not accept the key.") && button(&chat.root, "Try Again").is_none());
    send("Busy");
    let busy = asked();
    assert_eq!(busy.last().unwrap(), &user("Document: one\n\nBusy"));
    assert!(busy.iter().all(|m| m["content"] != "Key"));
    assert!(button(&chat.root, "Try Again").is_none() && find(chat.root.upcast_ref(), &|w| w.is::<gtk::Spinner>()).is_some());
    assert_eq!((asked(), asked()), (busy.clone(), busy.clone()));
    settle();
    assert!(sees(&chat, "Ollama is overloaded right now."));
    let again = button(&chat.root, "Try Again").unwrap();
    again.grab_focus();
    again.emit_clicked();
    settle();
    assert!(view.has_focus());
    assert_eq!((asked(), asked()), (busy.clone(), busy));
    settle();
    assert!(sees(&chat, "Back"));

    // Al parar se queda lo que había llegado.
    send("Long");
    asked();
    assert!(sees(&chat, "Half"));
    find(chat.root.upcast_ref(), &|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t == "Stop")).and_downcast::<gtk::Button>().unwrap().emit_clicked();
    send("More");
    let more = asked();
    assert_eq!(more[more.len() - 3..], [user("Long"), json!({ "role": "assistant", "content": "Half" }), user("More")]);

    settle();
    assert!(sees(&chat, "Last"));

    // Al abrirla otro día se ve igual y sigue donde estaba.
    let saved: Value = serde_json::from_str(&conversation.save().unwrap().to_string()).unwrap();
    assert!(told.get() > 5);
    let second = Rc::new(Assistant::new(&["Selection", "Document"]));
    window.set_child(Some(&second.root));
    let other = Conversation::new(&second, Account::new(Service::Mistral).model("m"), Doc(log.clone()));
    assert!(!other.restore(&saved) && other.save().is_none());
    let back = Conversation::new(&second, Account::new(Service::Ollama).base(&base).model("m"), Doc(log.clone()));
    assert!(back.restore(&saved));
    settle();
    assert_eq!(back.save().unwrap(), saved);
    assert_eq!(back.replies(), conversation.replies());
    for text in ["Hi", "New a", "Rejected", "The document has changed", "Done now", "Long", "Half", "Last"] {
        assert!(sees(&second, text), "{text}");
    }
    option(&second.root, "Accept").emit_clicked();
    assert_eq!(log.take(), ["accept c"]);
    back.ask("Go on");
    let on = asked();
    assert_eq!((&on[..more.len()], on.len()), (&more[..], more.len() + 2));
    settle();
    assert!(sees(&second, "Again"));
    window.set_child(Some(&chat.root));
    settle();

    // Otro servicio: no le llega nada de lo anterior, y el cambio sin contestar se quita.
    conversation.set_account(Account::new(Service::Mistral).model("m"));
    settle();
    assert_eq!(log.take(), ["discard c"]);
    assert!(sees(&chat, "is sent to Mistral") && !sees(&chat, "Long"));

    // Sin la clave, que el llavero no ha dado, no se pregunta nada.
    conversation.ask("Lost");
    settle();
    assert!(sees(&chat, "The Mistral key is missing.") && button(&chat.root, "Try Again").is_some());
}
