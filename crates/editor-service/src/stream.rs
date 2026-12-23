// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use editor_model::{BlockId, Intent, ModelError, Op, Position, Transaction, kinds};
use editor_store::AgentSession;
use serde_json::{Value, json};

use crate::{Code, NewBlock, Place, Refusal, Stream, edit};

pub(crate) fn stream(session: &mut AgentSession, stream: Stream) -> Result<Value, Refusal> {
    match stream {
        Stream::Open { id: Some(id), after: None, into: None, at: None, kind: None } => {
            open(session, id)
        }
        Stream::Open { id: Some(_), .. } => {
            Err(Refusal::new(Code::BadRequest, "`id` goes with no place and no type"))
        }
        Stream::Open { id: None, after, into, at, kind } => {
            let doc = session.read();
            let (parent, index) = edit::spot(&doc, Place::of(after, into, at)?, None)?;
            let kind = kind.unwrap_or_else(|| kinds::PARAGRAPH.to_owned());
            let block = NewBlock { kind, props: Default::default(), text: String::new() };
            let block = edit::new_block(&doc, &block, session.store_mut().ids())?;
            edit::fits(&doc, parent, &block.kind)?;
            let id = block.id;
            // Tried first: a block with no text takes no stream, and
            // then none is put in.
            let op = Op::InsertBlock { parent, index, block };
            let mut tried = doc;
            tried.apply(&op)?;
            text_end(&tried, id)?;
            session.apply(&Transaction::new(Intent::Agent).op(op))?;
            open(session, id)
        }
        Stream::Append { text } => {
            if session.stream_position().is_none() {
                let why = "no stream is open, or the block it wrote in is gone";
                return Err(Refusal::new(Code::NotOpen, why));
            }
            session.stream(&text)?;
            Ok(json!({}))
        }
        Stream::Close {} => Ok(json!({ "closed": session.end_stream() })),
    }
}

fn open(session: &mut AgentSession, id: BlockId) -> Result<Value, Refusal> {
    let end = text_end(&session.read(), id)?;
    session.begin_stream(Position::new(id, end))?;
    Ok(json!({ "id": id.to_string() }))
}

/// The length of a block's text, when it has text to write in.
fn text_end(doc: &editor_model::Document, id: BlockId) -> Result<usize, ModelError> {
    let block = doc.get(id).ok_or(ModelError::UnknownBlock(id))?;
    match doc.registry().edits_text(block) {
        true => Ok(block.content.len()),
        false => Err(ModelError::NoText),
    }
}
