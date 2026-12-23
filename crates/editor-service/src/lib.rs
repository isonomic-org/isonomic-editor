// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document tools (B14) as calls: read, edit and stream, in JSON,
//! for agents and for programs in other languages.
//!
//! [`serve`] answers one [`Request`] on an [`AgentSession`], which is a
//! replica of its own: what a caller edits is attributed to it and
//! undone apart from everyone else's. The [`Response`] holds the answer
//! and the update to send to the document's other replicas. The crate
//! carries nothing itself: whoever hosts it moves the bytes, keeps the
//! session's replica up to date, and checks that the caller may.
//!
//! ```
//! # let registry = editor_blocks::standard_registry().into();
//! # let page = editor_store::Store::new(registry, 1);
//! use editor_service::serve_json;
//! use editor_store::AgentSession;
//!
//! let mut session = AgentSession::start("Helper", &page, 2)?;
//! session.store_mut().set_normalizer(editor_blocks::normalizer());
//! let args = r##"{"operations": [{"op": "insert", "at": "end", "markdown": "# Plan"}]}"##;
//! let response = serve_json(&mut session, "doc.edit", args);
//! assert!(response.answer.is_ok());
//! // Send `response.update` to the other replicas.
//! # let mut page = page;
//! # page.import(&response.update)?;
//! # assert_eq!(page.version(), session.store().version());
//! # Ok::<(), editor_store::StoreError>(())
//! ```

mod edit;
mod read;
mod request;
mod stream;

use std::fmt;

use editor_model::ModelError;
use editor_store::{AgentSession, StoreError};
use serde_json::{Value, json};

pub use self::read::{MOST_PAGE_BLOCKS, MOST_PAGE_BYTES};
pub use self::request::{
    Edge, Format, MOST_OPERATIONS, NewBlock, Operation, Place, Read, Request, Stream,
};

/// One tool, as an agent harness lists it.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Tool {
    pub name: &'static str,
    /// The JSON Schema of its arguments, with a description and
    /// examples, as text.
    pub schema: &'static str,
}

/// The tools [`serve_json`] answers.
pub const TOOLS: [Tool; 3] = [
    Tool { name: "doc.read", schema: include_str!("../schemas/read.json") },
    Tool { name: "doc.edit", schema: include_str!("../schemas/edit.json") },
    Tool { name: "doc.stream", schema: include_str!("../schemas/stream.json") },
];

/// Why a call was refused. Nothing changed when it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: Code,
    /// What was wrong, for the caller to act on.
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Code {
    /// There is no such tool, or its arguments do not fit its schema.
    BadRequest,
    /// A block it names is not in the document.
    UnknownBlock,
    /// The edit does not fit the document, or passes one of its limits.
    Refused,
    /// No stream is open, or the block it wrote in is gone.
    NotOpen,
    /// The replica could not be written or read.
    Internal,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BadRequest => "bad_request",
            Self::UnknownBlock => "unknown_block",
            Self::Refused => "refused",
            Self::NotOpen => "not_open",
            Self::Internal => "internal",
        }
    }
}

impl Refusal {
    pub(crate) fn new(code: Code, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for Refusal {}

impl From<ModelError> for Refusal {
    fn from(error: ModelError) -> Self {
        let code = match error {
            ModelError::UnknownBlock(_) => Code::UnknownBlock,
            _ => Code::Refused,
        };
        Self::new(code, error.to_string())
    }
}

impl From<StoreError> for Refusal {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Model(error) => error.into(),
            other => Self::new(Code::Internal, other.to_string()),
        }
    }
}

/// What a call came to.
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    pub answer: Result<Value, Refusal>,
    /// The edit, for the document's other replicas to import; empty
    /// when nothing changed.
    pub update: Vec<u8>,
}

impl Response {
    /// The answer as the caller gets it: `{"ok": …}`, or
    /// `{"error": {"code": …, "message": …}}`.
    pub fn to_json(&self) -> Value {
        match &self.answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(why) => {
                json!({ "error": { "code": why.code.as_str(), "message": why.message } })
            }
        }
    }
}

/// Answers one request.
pub fn serve(session: &mut AgentSession, request: Request) -> Response {
    let before = session.store().version();
    let answer = match request {
        Request::Read(read) => read::read(&session.read(), &read),
        Request::Edit(operations) => edit::edit(session, &operations),
        Request::Stream(stream) => stream::stream(session, stream),
    };
    if session.store().version() == before {
        return Response { answer, update: Vec::new() };
    }
    match session.store().export_since(&before) {
        Ok(update) => Response { answer, update },
        Err(error) => Response { answer: Err(error.into()), update: Vec::new() },
    }
}

/// Answers a call of the tool `name` with `args`, a JSON object.
pub fn serve_json(session: &mut AgentSession, name: &str, args: &str) -> Response {
    match Request::parse(name, args) {
        Ok(request) => serve(session, request),
        Err(why) => Response { answer: Err(why), update: Vec::new() },
    }
}
