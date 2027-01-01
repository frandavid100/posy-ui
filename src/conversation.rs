//! Une la conversación del panel con el servicio de IA. Con la función `ai` de Cargo.
//!
//! Aquí se guarda lo dicho, se envía y se atiende lo que pide el modelo. La app solo da el texto del
//! documento y enseña, aplica o quita los cambios.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

use futures_util::StreamExt;
use gtk::glib;
use posy_ai::{Account, Answer, Call, Error, Event, Message, Outcome, Reply, Request, Running, Stop, Tool};

pub use posy_ai;
use serde_json::{Value, json};

use crate::{
    assistant::{Act, Assistant, Decision, Proposal},
    i18n::{fill, text},
};

/// Las veces seguidas que el modelo puede pedir cosas sin que nadie le conteste.
const ROUNDS: usize = 8;
/// Lo que se espera antes de insistir a un servicio saturado, y lo más que se espera si lo pide él.
const PAUSES: [Duration; 2] = [Duration::from_millis(1500), Duration::from_secs(4)];
const LONGEST: Duration = Duration::from_secs(15);

/// Lo que pone la app. Lo que es para el modelo no se traduce.
pub trait Document {
    /// Qué es la app y cómo tiene que contestar.
    fn system(&self) -> String;
    /// Lo que puede pedir el modelo.
    fn tools(&self) -> Vec<Tool>;
    /// Lo elegido arriba, por su número: el texto que se envía, diciendo qué es. Vacío si no hay nada.
    fn read(&self, scope: usize) -> String;
    /// Lo que se envía al pulsar una sugerencia.
    fn suggestion(&self, at: usize) -> String;
    /// Atiende una petición. Lo que trae no es de fiar: hay que comprobarlo. El error lo lee el modelo.
    fn answer(&self, call: &Call) -> Result<Answered, String>;
    /// Aplica el cambio, en un paso que se deshaga. `false` si el documento ya no es el mismo.
    fn accept(&self, id: &str) -> bool;
    /// Deja de enseñar el cambio.
    fn discard(&self, id: &str);
    /// Lleva al sitio del cambio.
    fn go(&self, id: &str);
}

pub enum Answered {
    /// Un cambio, que la app ya enseña en el documento. Nada sigue hasta que el usuario contesta.
    Proposal(Proposal),
    /// Algo que quería saber el modelo, como el contenido de otra hoja. Sigue solo.
    Text(String),
}

/// Lo que se contestará a una petición.
enum Waiting {
    Said(Outcome),
    /// El de la petición y el del cambio.
    Proposal(String, String),
}

/// Lo que se ve en el panel, para volver a ponerlo otro día.
enum Shown {
    Said(String),
    Reply(String),
    Proposal(Proposal),
}

pub struct Conversation {
    state: Rc<State>,
}

struct State {
    chat: Rc<Assistant>,
    document: Box<dyn Document>,
    account: RefCell<Account>,
    messages: RefCell<Vec<Message>>,
    shown: RefCell<Vec<Shown>>,
    changed: RefCell<Option<Rc<dyn Fn()>>>,
    /// Lo último que se envió del documento, para no repetirlo.
    sent: RefCell<String>,
    waiting: RefCell<Vec<Waiting>>,
    /// Todos los cambios propuestos. `None` es sin contestar.
    proposals: RefCell<HashMap<String, Option<Decision>>>,
    running: RefCell<Option<Running>>,
    /// Lo que ha llegado de la respuesta, por si se para.
    partial: RefCell<String>,
    /// Cambia con cada envío y al parar: lo que llegue de uno anterior no cuenta.
    turn: Cell<usize>,
    rounds: Cell<usize>,
    /// Cuántas veces seguidas ha contestado que está saturado.
    busy: Cell<usize>,
}

impl Conversation {
    /// Se queda con `chat.connect_act`. La app guarda la conversación mientras exista la ventana.
    pub fn new(chat: &Rc<Assistant>, account: Account, document: impl Document + 'static) -> Self {
        let state = Rc::new(State {
            chat: chat.clone(),
            document: Box::new(document),
            account: RefCell::new(account),
            messages: RefCell::default(),
            shown: RefCell::default(),
            changed: RefCell::default(),
            sent: RefCell::default(),
            waiting: RefCell::default(),
            proposals: RefCell::default(),
            running: RefCell::default(),
            partial: RefCell::default(),
            turn: Cell::default(),
            rounds: Cell::default(),
            busy: Cell::default(),
        });
        let weak = Rc::downgrade(&state);
        chat.connect_act(move |act| {
            if let Some(state) = weak.upgrade() {
                state.act(act);
            }
        });
        state.notice();
        Self { state }
    }

    /// Cambia de servicio, de modelo o de clave. Con otro servicio se empieza de nuevo: lo ya dicho se
    /// envió al anterior y no tiene por qué llegar a este.
    pub fn set_account(&self, account: Account) {
        let state = &self.state;
        let old = state.account.replace(account);
        let account = state.account.borrow();
        if old.service != account.service || old.base != account.base {
            state.clear();
            state.chat.clear();
        }
        drop(account);
        state.notice();
    }

    /// Envía algo escrito fuera de la conversación, como lo que la empieza.
    pub fn ask(&self, said: &str) {
        self.state.send(said, 0);
    }

    /// Las respuestas que ha dado el modelo.
    pub fn replies(&self) -> usize {
        self.state.messages.borrow().iter().filter(|one| matches!(one, Message::Assistant(answer) if !answer.text.trim().is_empty())).count()
    }

    /// Avisa cada vez que hay algo nuevo que guardar.
    pub fn connect_changed(&self, run: impl Fn() + 'static) {
        self.state.changed.replace(Some(Rc::new(run)));
    }

    /// Para seguir otro día en este equipo. Lleva el texto del documento que se envió: guárdalo solo
    /// donde pueda leerlo el usuario. `None` si está vacía.
    pub fn save(&self) -> Option<Value> {
        let state = &self.state;
        let (account, messages) = (state.account.borrow(), state.messages.borrow());
        if messages.is_empty() {
            return None;
        }
        let proposals = state.proposals.borrow();
        let shown = state.shown.borrow();
        let shown = shown.iter().map(|one| match one {
            Shown::Said(said) => json!({ "said": said }),
            Shown::Reply(reply) => json!({ "reply": reply }),
            Shown::Proposal(one) => {
                let decision = proposals.get(&one.id).copied().flatten().map(Decision::id);
                json!({ "proposal": one.id, "title": one.title, "text": one.text, "detail": one.detail, "decision": decision })
            }
        });
        let waiting = state.waiting.borrow();
        let waiting = waiting.iter().map(|one| match one {
            Waiting::Said(outcome) => outcome.save(),
            Waiting::Proposal(call, id) => json!({ "call": call, "proposal": id }),
        });
        Some(json!({
            "service": account.service.id(),
            "base": account.base,
            "messages": messages.iter().map(Message::save).collect::<Vec<_>>(),
            "sent": *state.sent.borrow(),
            "shown": shown.collect::<Vec<_>>(),
            "waiting": waiting.collect::<Vec<_>>(),
        }))
    }

    /// Pone en una conversación nueva lo que dio `save`. `false` si era con otro servicio, que no tiene
    /// por qué recibir lo que se dijo al anterior, o no se entiende. Después, la app cuenta con `decide`
    /// qué ha sido de cada cambio.
    pub fn restore(&self, saved: &Value) -> bool {
        let state = &self.state;
        {
            let account = state.account.borrow();
            if saved["service"] != account.service.id() || saved["base"] != account.base.as_str() {
                return false;
            }
        }
        let list = |name: &str| saved[name].as_array().cloned().unwrap_or_default();
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let messages: Option<Vec<_>> = list("messages").iter().map(Message::load).collect();
        let waiting: Option<Vec<_>> = list("waiting")
            .iter()
            .map(|one| match one["proposal"].as_str() {
                Some(id) => Some(Waiting::Proposal(text(&one["call"]), id.into())),
                None => Outcome::load(one).map(Waiting::Said),
            })
            .collect();
        let (Some(messages), Some(waiting)) = (messages.filter(|all| !all.is_empty()), waiting) else { return false };
        state.messages.replace(messages);
        state.waiting.replace(waiting);
        state.sent.replace(text(&saved["sent"]));
        for one in list("shown") {
            let shown = if let Some(said) = one["said"].as_str() {
                state.chat.say(said);
                Shown::Said(said.into())
            } else if let Some(reply) = one["reply"].as_str() {
                state.chat.start();
                state.chat.append(reply);
                state.chat.finish();
                Shown::Reply(reply.into())
            } else if let Some(id) = one["proposal"].as_str() {
                let proposal = Proposal { id: id.into(), title: text(&one["title"]), text: text(&one["text"]), detail: text(&one["detail"]) };
                state.chat.propose(&proposal);
                let decision = one["decision"].as_str().and_then(Decision::from_id);
                state.chat.decide(id, decision);
                state.proposals.borrow_mut().insert(id.into(), decision);
                Shown::Proposal(proposal)
            } else {
                continue;
            };
            state.shown.borrow_mut().push(shown);
        }
        true
    }

    /// Lo que pasa con un cambio sin usar el panel: se acepta en el documento, se deshace (`None`) o
    /// deja de valer.
    pub fn decide(&self, id: &str, decision: Option<Decision>) {
        self.state.decide(id, decision);
    }
}

impl Drop for Conversation {
    fn drop(&mut self) {
        self.state.cut();
    }
}

impl Decision {
    fn id(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Discarded => "discarded",
            Self::Outdated => "outdated",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        [Self::Accepted, Self::Discarded, Self::Outdated].into_iter().find(|one| one.id() == id)
    }
}

impl State {
    fn tell(&self) {
        let run = self.changed.borrow().clone();
        if let Some(run) = run {
            run();
        }
    }

    fn act(self: &Rc<Self>, act: Act) {
        match act {
            Act::Send(said, scope) => self.send(&said, scope),
            Act::Suggestion(at, scope) => self.send(&self.document.suggestion(at), scope),
            Act::Stop => self.stop(),
            Act::New => self.clear(),
            Act::Retry => {
                self.rounds.set(0);
                self.busy.set(0);
                self.start();
            }
            Act::Go(id) => self.document.go(&id),
            Act::Accept(id) => {
                let applied = self.document.accept(&id);
                if !applied {
                    self.document.discard(&id);
                }
                self.decide(&id, Some(if applied { Decision::Accepted } else { Decision::Outdated }));
            }
            Act::Discard(id) => {
                self.document.discard(&id);
                self.decide(&id, Some(Decision::Discarded));
            }
        }
    }

    fn notice(&self) {
        let account = self.account.borrow();
        self.chat.set_notice(&if account.stays_here() {
            text("Nothing leaves this computer.").to_string()
        } else {
            fill(text("What you write and what you choose above is sent to {service}."), &[("service", &name(&account))])
        });
    }

    fn decide(&self, id: &str, decision: Option<Decision>) {
        if let Some(old) = self.proposals.borrow_mut().get_mut(id) {
            *old = decision;
        }
        self.chat.decide(id, decision);
        self.tell();
    }

    fn send(self: &Rc<Self>, said: &str, scope: usize) {
        if self.running.borrow().is_some() {
            self.stop();
        }
        self.settle();
        // El anterior no tuvo respuesta. Dos seguidos no los admiten todos.
        if matches!(self.messages.borrow().last(), Some(Message::User(_))) {
            self.messages.borrow_mut().pop();
            self.sent.take();
        }
        let read = self.document.read(scope);
        let whole = if read.is_empty() || *self.sent.borrow() == read { said.to_string() } else { format!("{read}\n\n{said}") };
        if !read.is_empty() {
            self.sent.replace(read);
        }
        self.messages.borrow_mut().push(Message::User(whole));
        self.chat.say(said);
        self.shown.borrow_mut().push(Shown::Said(said.into()));
        self.tell();
        self.rounds.set(0);
        self.busy.set(0);
        self.start();
    }

    /// Contesta lo que quedaba por contestar, con lo que se ha decidido hasta ahora.
    fn settle(&self) {
        let waiting = self.waiting.take();
        if waiting.is_empty() {
            return;
        }
        let proposals = self.proposals.borrow();
        let outcomes = waiting.into_iter().map(|one| match one {
            Waiting::Said(outcome) => outcome,
            Waiting::Proposal(call, id) => {
                let said = match proposals.get(&id).copied().flatten() {
                    Some(Decision::Accepted) => "The user accepted this change. It is in the document now.",
                    Some(Decision::Discarded) => "The user discarded this change. The document has not changed.",
                    Some(Decision::Outdated) => "The document had changed, so this change was not applied.",
                    None => "The user has seen this change but has not accepted or discarded it yet. It is not in the document.",
                };
                Outcome { id: call, text: said.into(), failed: false }
            }
        });
        self.messages.borrow_mut().push(Message::Outcomes(outcomes.collect()));
    }

    fn start(self: &Rc<Self>) {
        self.cut();
        self.chat.start();
        // El llavero no la ha dado al abrir la app. El servicio diría que no es buena.
        let missing = {
            let account = self.account.borrow();
            (account.key.is_none() && account.service.needs_key())
                .then(|| fill(text("The {service} key is missing. Write it in the assistant settings."), &[("service", &name(&account))]))
        };
        match missing {
            Some(missing) => self.chat.fail(&missing, true),
            None => self.ask(),
        }
    }

    fn ask(self: &Rc<Self>) {
        let request = Request { system: self.document.system(), messages: self.messages.borrow().clone(), tools: self.document.tools() };
        let (tell, mut events) = futures_channel::mpsc::unbounded();
        let running = posy_ai::start(self.account.borrow().clone(), request, move |event| drop(tell.unbounded_send(event)));
        self.running.replace(Some(running));
        let (weak, turn) = (Rc::downgrade(self), self.turn.get());
        glib::spawn_future_local(async move {
            while let Some(event) = events.next().await {
                let Some(state) = weak.upgrade().filter(|state| state.turn.get() == turn) else { return };
                match event {
                    Event::Text(more) => {
                        state.chat.append(&more);
                        state.partial.borrow_mut().push_str(&more);
                    }
                    Event::Done(result) => state.done(result),
                }
            }
        });
    }

    /// Un servicio saturado suele contestar al momento siguiente: se insiste un poco antes de decirlo.
    fn insist(self: &Rc<Self>, wait: Option<Duration>) -> bool {
        let Some(&pause) = PAUSES.get(self.busy.get()) else { return false };
        let pause = wait.unwrap_or(pause);
        if pause > LONGEST {
            return false;
        }
        self.busy.set(self.busy.get() + 1);
        let (weak, turn) = (Rc::downgrade(self), self.turn.get());
        glib::timeout_add_local_once(pause, move || {
            if let Some(state) = weak.upgrade().filter(|state| state.turn.get() == turn) {
                state.ask();
            }
        });
        true
    }

    fn done(self: &Rc<Self>, result: Result<Reply, Error>) {
        let started = !self.partial.borrow().is_empty();
        self.cut();
        if let Err(Error::Busy(wait)) = &result
            && !started
            && self.insist(*wait)
        {
            return;
        }
        self.busy.set(0);
        let reply = match result {
            Ok(reply) => reply,
            Err(error) => return self.chat.fail(&problem(&error, &self.account.borrow()), error.is_passing()),
        };
        // Sin nada escrito, algunos servicios no lo admiten de vuelta.
        let blank = reply.answer.text.trim().is_empty() && reply.answer.calls.is_empty();
        if reply.stop == Stop::Refused || blank {
            return self.chat.fail(&fill(text("{service} did not answer this. Try asking in another way."), &[("service", &name(&self.account.borrow()))]), false);
        }
        let calls = reply.answer.calls.clone();
        self.replied(&reply.answer.text);
        self.messages.borrow_mut().push(Message::Assistant(reply.answer));
        if reply.stop == Stop::Length {
            self.tell();
            return self.chat.fail(text("The answer was too long and is not complete."), false);
        }
        self.chat.finish();
        let mut more = false;
        for call in calls {
            let said = |text, failed| Waiting::Said(Outcome { id: call.id.clone(), text, failed });
            let waiting = match self.document.answer(&call) {
                Ok(Answered::Proposal(proposal)) => {
                    self.chat.propose(&proposal);
                    self.shown.borrow_mut().push(Shown::Proposal(proposal.clone()));
                    self.proposals.borrow_mut().insert(proposal.id.clone(), None);
                    Waiting::Proposal(call.id.clone(), proposal.id)
                }
                Ok(Answered::Text(text)) => {
                    more = true;
                    said(text, false)
                }
                Err(text) => {
                    more = true;
                    said(text, true)
                }
            };
            self.waiting.borrow_mut().push(waiting);
        }
        if more {
            self.settle();
        }
        self.tell();
        if more {
            self.rounds.set(self.rounds.get() + 1);
            if self.rounds.get() < ROUNDS {
                self.start();
            } else {
                self.chat.fail(text("The assistant is taking too many steps. You can let it go on."), true);
            }
        }
    }

    fn replied(&self, text: &str) {
        if !text.trim().is_empty() {
            self.shown.borrow_mut().push(Shown::Reply(text.into()));
        }
    }

    fn stop(&self) {
        let said = self.partial.take();
        self.cut();
        self.chat.finish();
        if !said.trim().is_empty() {
            self.replied(&said);
            self.messages.borrow_mut().push(Message::Assistant(Answer::new(&said)));
            self.tell();
        }
    }

    /// Corta la conexión. Lo que ya venía de camino no cuenta.
    fn cut(&self) {
        self.turn.set(self.turn.get() + 1);
        self.partial.take();
        self.running.take();
    }

    /// La conversación se ha vaciado: los cambios sin contestar se quedarían sin botones.
    fn clear(&self) {
        self.cut();
        self.messages.take();
        self.shown.take();
        self.sent.take();
        self.waiting.take();
        for (id, _) in self.proposals.take().into_iter().filter(|(_, decision)| decision.is_none()) {
            self.document.discard(&id);
        }
        self.tell();
    }
}

pub(crate) fn name(account: &Account) -> String {
    // De otro servicio solo se sabe la dirección.
    if account.service == posy_ai::Service::Other {
        let host = account.base.split("://").last().unwrap_or_default();
        return host.split('/').next().unwrap_or_default().into();
    }
    account.service.name().into()
}

/// Qué ha pasado y qué puede hacer el usuario.
pub fn problem(error: &Error, account: &Account) -> String {
    let name = name(account);
    let named = |text| fill(text, &[("service", &name), ("model", &account.model)]);
    match error {
        Error::Key => named(text("{service} does not accept the key. Change it in the assistant settings.")),
        Error::Credit => named(text("Your {service} account has no credit left.")),
        Error::Busy(_) => named(text("{service} is overloaded right now. Try again in a while, or choose another model in the assistant settings.")),
        Error::Limit(said) => {
            let limit = named(text("You have reached a limit of {service}. Wait a little, or choose another model in the assistant settings."));
            if said.is_empty() { limit } else { format!("{limit}\n\n{}", fill(text("{service} says: {message}"), &[("service", &name), ("message", said)])) }
        }
        Error::TooLong => text("This is too long for the model. Select only a part, or start a new conversation.").into(),
        Error::Model => named(text("{service} does not have the model “{model}”. Choose another in the assistant settings.")),
        Error::Offline => named(text("Could not connect to {service}. Check your internet connection.")),
        Error::LocalOff => named(text("{service} is not open on this computer.")),
        Error::Timeout => named(text("{service} is taking too long to answer.")),
        Error::Exposed => text("The address must begin with https, so that nobody else can read the key.").into(),
        Error::Service(said) => fill(text("{service} says: {message}"), &[("service", &name), ("message", said)]),
        Error::Broken => named(text("The answer from {service} was cut off.")),
    }
}
