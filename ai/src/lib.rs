//! Conversaciones con un servicio de IA o con un modelo del propio equipo.
//!
//! No tiene interfaz ni depende de GTK. Nada se conecta hasta que la app llama a [`start`] o a
//! [`models`], con una cuenta que ha puesto el usuario.
//!
//! ```no_run
//! use posy_ai::{Account, Event, Message, Request, Service};
//! let account = Account::new(Service::Ollama).model("gemma4:12b");
//! let request = Request { system: "Responde en español.".into(), messages: vec![Message::User("Hola".into())], ..Default::default() };
//! let running = posy_ai::start(account, request, |event| match event {
//!     Event::Text(more) => print!("{more}"),
//!     Event::Done(result) => println!("{result:?}"),
//! });
//! // running.cancel() o soltarlo corta la conexión.
//! # drop(running);
//! ```
mod account;
mod anthropic;
mod error;
pub mod keys;
mod net;
mod openai;
mod sse;
mod talk;

pub use account::{Account, Key, Service};
pub use error::Error;
pub use net::{Model, Running, models, preferred, start};
pub use talk::{Answer, Call, Event, Message, Outcome, Reply, Request, Stop, Tool};
