//! Conversaciones con un servidor simulado en este equipo. Nada sale de él.
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

use posy_ai::{Account, Error, Event, Key, Message, Outcome, Reply, Request, Running, Service, Stop, Tool, models, start};
use serde_json::{Value, json};

/// Lo que ha recibido el servidor.
struct Asked {
    line: String,
    headers: String,
    body: Value,
}

/// Atiende una petición por cada respuesta, y devuelve lo que le han pedido.
fn serve(answers: Vec<String>) -> (String, Receiver<Asked>) {
    serve_with(answers, |mut stream, answer| {
        // En trozos raros, que también parten las letras con acento.
        for part in answer.as_bytes().chunks(7) {
            if stream.write_all(part).is_err() {
                return;
            }
        }
    })
}

fn serve_with(answers: Vec<String>, run: impl Fn(TcpStream, String) + Send + 'static) -> (String, Receiver<Asked>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tell, asked) = mpsc::channel();
    std::thread::spawn(move || {
        for answer in answers {
            let (stream, _) = listener.accept().unwrap();
            stream.set_nodelay(true).unwrap();
            let mut from = BufReader::new(stream.try_clone().unwrap());
            let (mut line, mut headers) = (String::new(), String::new());
            from.read_line(&mut line).unwrap();
            while !headers.ends_with("\r\n\r\n") && headers != "\r\n" {
                from.read_line(&mut headers).unwrap();
            }
            let headers = headers.to_lowercase();
            let size = headers.lines().find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
            let mut body = vec![0; size];
            from.read_exact(&mut body).unwrap();
            tell.send(Asked { line: line.trim().into(), headers, body: serde_json::from_slice(&body).unwrap_or(Value::Null) }).unwrap();
            run(stream, answer);
        }
    });
    (base, asked)
}

fn ok(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{body}")
}

fn failed(status: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
}

fn events(list: &[Value]) -> String {
    ok(&list.iter().map(|event| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap_or("x"))).collect::<String>())
}

fn chunks(list: &[Value]) -> String {
    ok(&(list.iter().map(|chunk| format!("data: {chunk}\n\n")).collect::<String>() + "data: [DONE]\n\n"))
}

fn delta(delta: Value, stop: Option<&str>) -> Value {
    json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": stop }] })
}

fn run(account: &Account, request: Request) -> (Running, Receiver<Event>) {
    let (tell, events) = mpsc::channel();
    (start(account.clone(), request, move |event| drop(tell.send(event))), events)
}

fn wait(account: &Account, request: Request) -> (String, Result<Reply, Error>) {
    let (_running, events) = run(account, request);
    let mut text = String::new();
    loop {
        match events.recv_timeout(Duration::from_secs(10)).expect("no ha terminado") {
            Event::Text(more) => text.push_str(&more),
            Event::Done(result) => return (text, result),
        }
    }
}

fn ask(text: &str) -> Request {
    Request { system: "Sé breve.".into(), messages: vec![Message::User(text.into())], tools: vec![] }
}

fn tool() -> Tool {
    Tool { name: "propose".into(), description: "Propone un cambio".into(), schema: json!({ "type": "object", "properties": { "text": { "type": "string" } } }) }
}

fn account(service: Service, base: &str) -> Account {
    Account::new(service).base(base).model("modelo").key(Key::new("clave-secreta"))
}

#[test]
fn openai_format() {
    let (base, asked) = serve(vec![chunks(&[
        delta(json!({ "role": "assistant", "content": "" }), None),
        delta(json!({ "content": "Año" }), None),
        delta(json!({ "content": " nuevo" }), None),
        delta(json!({}), Some("stop")),
        json!({ "choices": [], "usage": { "total_tokens": 9 } }),
    ])]);
    let (text, reply) = wait(&account(Service::OpenAi, &base), ask("¿Qué es hoy?"));
    let reply = reply.unwrap();
    assert_eq!((text.as_str(), reply.answer.text.as_str(), reply.stop), ("Año nuevo", "Año nuevo", Stop::End));
    let asked = asked.recv().unwrap();
    assert_eq!(asked.line, "POST /v1/chat/completions HTTP/1.1");
    assert!(asked.headers.contains("authorization: bearer clave-secreta\r\n"));
    assert!(asked.headers.contains("user-agent: posy-ai\r\n"));
    assert_eq!(asked.body, json!({ "model": "modelo", "stream": true, "messages": [{ "role": "system", "content": "Sé breve." }, { "role": "user", "content": "¿Qué es hoy?" }] }));
}

#[test]
fn anthropic_format() {
    let (base, asked) = serve(vec![events(&[
        json!({ "type": "message_start", "message": { "id": "msg_1", "content": [] } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } }),
        json!({ "type": "ping" }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": "Hola" } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } }),
        json!({ "type": "message_stop" }),
    ])]);
    let (text, reply) = wait(&account(Service::Anthropic, &base), ask("Saluda"));
    assert_eq!((text.as_str(), reply.unwrap().stop), ("Hola", Stop::End));
    let asked = asked.recv().unwrap();
    assert_eq!(asked.line, "POST /v1/messages HTTP/1.1");
    assert!(asked.headers.contains("x-api-key: clave-secreta\r\n") && asked.headers.contains("anthropic-version: 2026-10-21\r\n"));
    assert!(!asked.headers.contains("authorization"));
    assert_eq!(asked.body["system"], "Sé breve.");
    assert_eq!(asked.body["messages"], json!([{ "role": "user", "content": "Saluda" }]));
}

/// El modelo propone un cambio, la app contesta y el modelo sigue. Lo que pensó vuelve intacto.
#[test]
fn calls_in_anthropic_format() {
    let (base, asked) = serve(vec![
        events(&[
            json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "thinking", "thinking": "", "signature": "" } }),
            json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "signature_delta", "signature": "FIRMA" } }),
            json!({ "type": "content_block_stop", "index": 0 }),
            json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "tool_use", "id": "t1", "name": "propose", "input": {} } }),
            json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "input_json_delta", "partial_json": "{\"text\": \"a" } }),
            json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "input_json_delta", "partial_json": "ño\"}" } }),
            json!({ "type": "content_block_stop", "index": 1 }),
            json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use" } }),
            json!({ "type": "message_stop" }),
        ]),
        events(&[
            json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "Hecho" } }),
            json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } }),
            json!({ "type": "message_stop" }),
        ]),
    ]);
    let account = account(Service::Anthropic, &base);
    let mut request = Request { tools: vec![tool()], ..ask("Cámbialo") };
    let reply = wait(&account, request.clone()).1.unwrap();
    assert_eq!(reply.stop, Stop::Calls);
    assert_eq!((reply.answer.calls[0].name.as_str(), &reply.answer.calls[0].input), ("propose", &json!({ "text": "año" })));
    request.messages.push(Message::Assistant(reply.answer.clone()));
    request.messages.push(Message::Outcomes(vec![Outcome { id: "t1".into(), text: "Enseñado".into(), failed: false }]));
    assert_eq!(wait(&account, request.clone()).0, "Hecho");
    asked.recv().unwrap();
    let body = asked.recv().unwrap().body;
    assert_eq!(body["tools"][0]["input_schema"]["type"], "object");
    assert_eq!(
        body["messages"][1]["content"],
        json!([{ "type": "thinking", "thinking": "", "signature": "FIRMA" }, { "type": "tool_use", "id": "t1", "name": "propose", "input": { "text": "año" } }])
    );
    assert_eq!(body["messages"][2]["content"][0], json!({ "type": "tool_result", "tool_use_id": "t1", "content": "Enseñado", "is_error": false }));

    // Otro servicio sigue la misma conversación sin lo que no entiende.
    let (base, asked) = serve(vec![chunks(&[delta(json!({ "content": "Sí" }), Some("stop"))])]);
    wait(&Account::new(Service::Ollama).base(&base).model("m"), request).1.unwrap();
    let asked = asked.recv().unwrap();
    assert!(!asked.headers.contains("authorization"));
    assert_eq!(asked.body["messages"][2]["tool_calls"][0]["function"], json!({ "name": "propose", "arguments": "{\"text\":\"año\"}" }));
    assert_eq!(asked.body["messages"][3], json!({ "role": "tool", "tool_call_id": "t1", "content": "Enseñado" }));
}

#[test]
fn calls_in_openai_format() {
    let part = |part: Value| delta(json!({ "tool_calls": [part] }), None);
    let (base, asked) = serve(vec![
        // OpenAI: por partes y con número.
        chunks(&[
            part(json!({ "index": 0, "id": "a", "function": { "name": "propose", "arguments": "" } })),
            part(json!({ "index": 0, "function": { "arguments": "{\"text\":" } })),
            part(json!({ "index": 0, "function": { "arguments": "\"1\"}" } })),
            part(json!({ "index": 1, "id": "b", "function": { "name": "propose", "arguments": "{}" } })),
            delta(json!({}), Some("tool_calls")),
        ]),
        // Google: enteras, con el mismo número y una firma. Y acaba con «stop».
        chunks(&[
            part(json!({ "index": 0, "id": "a", "function": { "name": "propose", "arguments": "{\"text\":\"1\"}" }, "extra_content": { "google": { "thought_signature": "F" } } })),
            part(json!({ "index": 0, "id": "b", "function": { "name": "propose", "arguments": "{}" } })),
            delta(json!({}), Some("stop")),
        ]),
        chunks(&[delta(json!({ "content": "Ya" }), Some("stop"))]),
    ]);
    let request = Request { tools: vec![tool()], ..ask("Cámbialo") };
    for service in [Service::OpenAi, Service::Google] {
        let reply = wait(&account(service, &base), request.clone()).1.unwrap();
        assert_eq!(reply.stop, Stop::Calls);
        let calls: Vec<_> = reply.answer.calls.iter().map(|call| (call.id.as_str(), call.input.clone())).collect();
        assert_eq!(calls, [("a", json!({ "text": "1" })), ("b", json!({}))], "{service:?}");
        if service == Service::Google {
            let mut request = request.clone();
            request.messages.push(Message::Assistant(reply.answer));
            wait(&account(service, &base), request).1.unwrap();
        }
    }
    let last = asked.iter().nth(2).unwrap().body;
    assert_eq!(last["messages"][2]["tool_calls"][0]["extra_content"]["google"]["thought_signature"], "F");
}

#[test]
fn what_can_go_wrong() {
    let with = |answer: String, service: Service| {
        let (base, _asked) = serve(vec![answer]);
        wait(&account(service, &base), ask("a")).1
    };
    let open = |answer| with(answer, Service::OpenAi);
    assert_eq!(open(failed("401 Unauthorized", r#"{"error":{"message":"Incorrect API key provided: clave-secreta"}}"#)), Err(Error::Key));
    assert_eq!(open(failed("500 X", r#"{"error":{"message":"mal con clave-secreta"}}"#)), Err(Error::Service("mal con …".into())));
    let busy = failed("429 X", "{}").replace("connection:", "retry-after: 7\r\nconnection:");
    assert_eq!(open(busy), Err(Error::Busy(Some(Duration::from_secs(7)))));
    // No se sigue una redirección: se llevaría la clave.
    assert_eq!(open(failed("302 Found", "").replace("connection:", "location: http://127.0.0.1:9/\r\nconnection:")), Err(Error::Model));
    assert_eq!(open(ok("<html>hola</html>")), Err(Error::Broken));
    assert_eq!(open(ok("data: {mal\n\n")), Err(Error::Broken));
    // Cortada a medias, en los dos formatos.
    assert_eq!(open(ok("data: {\"choices\":[{\"delta\":{\"content\":\"a\"}}]}\n\n")), Err(Error::Broken));
    let cut = ok("data: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"text\",\"text\":\"a\"}}\n\n");
    assert_eq!(with(cut, Service::Anthropic), Err(Error::Broken));
    let overloaded = events(&[json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } })]);
    assert_eq!(with(overloaded, Service::Anthropic), Err(Error::Busy(None)));
    // Una petición con argumentos que no se entienden no llega a la app.
    let call = json!({ "tool_calls": [{ "index": 0, "id": "a", "function": { "name": "propose", "arguments": "{\"text\":" } }] });
    assert_eq!(open(chunks(&[delta(call.clone(), Some("tool_calls"))])), Err(Error::Broken));
    // Pero si se ha quedado a medias por larga, queda lo escrito.
    let long = open(chunks(&[delta(json!({ "content": "Uno" }), None), delta(call, Some("length"))])).unwrap();
    assert_eq!((long.stop, long.answer.text.as_str(), long.answer.calls.len()), (Stop::Length, "Uno", 0));
    assert_eq!(open(chunks(&[delta(json!({ "refusal": "No puedo" }), Some("stop"))])).unwrap().stop, Stop::Refused);

    let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    assert_eq!(wait(&account(Service::Ollama, &format!("http://{nobody}/v1")), ask("a")).1, Err(Error::LocalOff));
    // Sin abrir ninguna conexión.
    assert_eq!(wait(&account(Service::Other, "http://192.0.2.1/v1"), ask("a")).1, Err(Error::Exposed));
    assert_eq!(models(&account(Service::Other, "http://192.0.2.1/v1")), Err(Error::Exposed));
}

/// Parar corta la conexión en el momento, antes de la primera palabra y a media respuesta, y la app no
/// vuelve a saber de ella.
#[test]
fn cancelling() {
    for started in [false, true] {
        let (closed, was_closed) = mpsc::channel();
        let (base, asked) = serve_with(vec![String::new()], move |mut stream, _| {
            if started {
                stream.write_all(ok("data: {\"choices\":[{\"delta\":{\"content\":\"a\"}}]}\n\n").as_bytes()).unwrap();
            }
            // Hasta que el otro lado cierra.
            stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let _ = closed.send(matches!(stream.read(&mut [0]), Ok(0) | Err(_)).then(Instant::now));
        });
        let (mut running, events) = run(&Account::new(Service::Ollama).base(&base).model("m"), ask("a"));
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        if started {
            assert!(matches!(events.recv_timeout(Duration::from_secs(10)), Ok(Event::Text(text)) if text == "a"));
        }
        let now = Instant::now();
        running.cancel();
        let closed = was_closed.recv_timeout(Duration::from_secs(10)).unwrap().expect("sigue abierta");
        assert!(closed.duration_since(now) < Duration::from_secs(2));
        // El hilo termina y suelta el canal sin haber dicho nada más.
        assert_eq!(events.recv_timeout(Duration::from_secs(10)).map(|event| format!("{event:?}")), Err(mpsc::RecvTimeoutError::Disconnected));
        running.cancel();
    }
}

#[test]
fn list_of_models() {
    let (base, asked) = serve(vec![
        failed("200 OK", r#"{"data":[{"id":"models/gemini-b"},{"id":"models/embedding-1"},{"id":"models/gemini-a"}]}"#),
        failed("200 OK", r#"{"data":[{"id":"claude-z","display_name":"Claude Z"},{"id":"claude-a","display_name":"Claude A"}]}"#),
        failed("200 OK", r#"{"object":"list","data":null}"#),
        failed("200 OK", r#"{"hola":1}"#),
        failed("401 No", r#"{"detail":"Invalid API Key"}"#),
    ]);
    let names = |service| models(&account(service, &base)).map(|list| list.into_iter().map(|model| model.name).collect::<Vec<_>>());
    assert_eq!(names(Service::Google).unwrap(), ["gemini-a", "gemini-b"]);
    assert_eq!(names(Service::Anthropic).unwrap(), ["Claude Z", "Claude A"]);
    assert_eq!(names(Service::Ollama).unwrap(), [""; 0]);
    assert_eq!(names(Service::Other), Err(Error::Model));
    assert_eq!(names(Service::Mistral), Err(Error::Key));
    let lines: Vec<_> = asked.iter().take(2).map(|asked| asked.line).collect();
    assert_eq!(lines, ["GET /v1/models HTTP/1.1", "GET /v1/models?limit=1000 HTTP/1.1"]);
}
