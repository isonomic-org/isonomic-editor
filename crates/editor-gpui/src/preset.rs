// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets: what an editor offers, for a full page, a composer or a
//! document that is only read.

use editor_blocks::MenuEntry;
use editor_model::{Op, Transaction, kinds};
use ui::Context;

use crate::keys::SubmitPolicy;
use crate::state::EditorState;

/// The kinds of editor the view can be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset {
    /// A full page: every block type, the block handle and menu, and
    /// Enter splits a block.
    #[default]
    Document,
    /// A comment or a composer: the block types in [`COMPACT_KINDS`],
    /// no block handle or menu, and Enter submits.
    Compact,
    /// Selectable and copyable; nothing changes it, and no handle,
    /// menu or format toolbar shows.
    ReadOnly,
}

/// The block types a [`Preset::Compact`] editor turns text into.
pub const COMPACT_KINDS: &[&str] =
    &[kinds::PARAGRAPH, kinds::BULLETED, kinds::NUMBERED, kinds::TODO, kinds::QUOTE, kinds::CODE];

impl Preset {
    /// Whether text can be turned into blocks of `kind`.
    pub fn offers(self, kind: &str) -> bool {
        match self {
            Preset::Compact => COMPACT_KINDS.contains(&kind),
            Preset::Document | Preset::ReadOnly => true,
        }
    }

    /// Whether each block has a handle that opens the block menu.
    pub fn has_block_menu(self) -> bool {
        self == Preset::Document
    }

    /// Whether the editor is as tall as its text, growing and shrinking
    /// with it, rather than filling its parent and scrolling: Compact.
    /// A host that wants it held to some height puts it in a parent
    /// that scrolls.
    pub fn grows(self) -> bool {
        self == Preset::Compact
    }
}

impl EditorState {
    pub fn preset(&self) -> Preset {
        self.preset
    }

    /// Makes this the kind of editor `preset` says. The submit policy
    /// follows it: Compact submits on Enter, the others split. A
    /// preview stays read-only whatever the preset.
    pub fn set_preset(&mut self, preset: Preset, cx: &mut Context<Self>) {
        self.preset = preset;
        self.submit = match preset {
            Preset::Compact => SubmitPolicy::Submit,
            Preset::Document | Preset::ReadOnly => SubmitPolicy::Newline,
        };
        if !preset.has_block_menu() {
            self.close_block_menu(cx);
        }
        if preset == Preset::ReadOnly {
            self.close_menu(cx);
        }
        cx.notify();
    }

    /// The insert menu's entries that the preset offers.
    pub(crate) fn offered(&self, entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
        entries.into_iter().filter(|entry| self.preset.offers(entry.kind)).collect()
    }

    /// Whether a transaction only makes blocks of types the preset
    /// offers. Input rules and turning a block into another type are
    /// held to it; splitting keeps the type it has, and a paste is held
    /// to the preset's types before it is made (see `paste_fragment`).
    pub(crate) fn offers_tx(&self, tx: &Transaction) -> bool {
        tx.ops.iter().all(|op| match op {
            Op::SetKind { kind, .. } => self.preset.offers(kind.as_str()),
            Op::InsertBlock { block, .. } => self.preset.offers(block.kind.as_str()),
            _ => true,
        })
    }
}
