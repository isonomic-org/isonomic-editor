// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Registered tunes (B23): settings a block may carry, declared once
//! with their type, default, rule, title and choices. A type takes all
//! tunes, none, or a named set. An edit made here that sets a
//! registered tune a block's type does not take, or to a value that
//! does not fit, is refused whole; a tune nobody registered is kept and
//! not checked, as an undeclared property is.

use crate::{BlockKind, PropDef, PropType, PropValue, RegisterError, Registry, names};

/// The most tunes an app registers, the standard ones not counted
/// (B27).
pub const MOST_TUNES: usize = 1024;

/// One value a tune offers, with what the block menu calls it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TuneChoice {
    pub value: PropValue,
    pub title: String,
}

/// A tune: a setting any block of a type that takes it may carry.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TuneDef {
    /// Its name, type, default and rule, as a property's.
    pub def: PropDef,
    /// What the block menu calls it.
    pub title: String,
    /// The values the block menu offers, in order. Empty for a `Bool`
    /// tune, which the menu shows as a switch. A value that is not one
    /// of them does not fit.
    pub choices: Vec<TuneChoice>,
}

impl TuneDef {
    pub fn new(name: &str, title: &str, ty: PropType, default: PropValue) -> Self {
        let def = PropDef::new(name, ty, default);
        Self { def, title: title.to_owned(), choices: Vec::new() }
    }

    /// Adds a value the block menu offers.
    pub fn choice(mut self, value: impl Into<PropValue>, title: &str) -> Self {
        self.choices.push(TuneChoice { value: value.into(), title: title.to_owned() });
        self
    }

    pub fn name(&self) -> &str {
        &self.def.name
    }

    /// Whether `value` has the tune's type, passes its rule and is one
    /// of its choices when it has any.
    pub fn fits(&self, value: &PropValue) -> bool {
        self.def.fits(value)
            && (self.choices.is_empty() || self.choices.iter().any(|c| c.value == *value))
    }
}

/// Which registered tunes a type takes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum TunePolicy {
    /// Every one.
    #[default]
    All,
    None,
    /// These, by name.
    Only(Vec<String>),
}

impl TunePolicy {
    pub fn takes(&self, tune: &str) -> bool {
        match self {
            Self::All => true,
            Self::None => false,
            Self::Only(names) => names.iter().any(|name| name == tune),
        }
    }
}

impl Registry {
    /// Registers a tune, after checking it: its name is a standard or an
    /// app's name, not registered yet; its default and every choice fit
    /// it; it is a `Bool` without choices or has choices, so the block
    /// menu can set it;
    /// an app has at most [`MOST_TUNES`]. A tune refused changes nothing.
    pub fn register_tune(&mut self, tune: TuneDef) -> Result<(), RegisterError> {
        let name = tune.name().to_owned();
        if !names::is_standard_name(&name) && !names::is_app_name(&name) {
            return Err(RegisterError::Tune(name));
        }
        let twice = self.tunes.iter().any(|known| known.name() == name);
        let fits = tune.def.fits(&tune.def.default)
            && tune.choices.iter().all(|choice| tune.def.fits(&choice.value));
        // The block menu shows a switch or the choices: a tune with
        // neither could not be set there.
        // A switch has no choices; anything else has some.
        let shown = (tune.def.ty == PropType::Bool) == tune.choices.is_empty();
        let apps = self.tunes.iter().filter(|known| known.name().contains('.')).count();
        let over = name.contains('.') && apps >= MOST_TUNES;
        if twice || !fits || !shown || over {
            return Err(RegisterError::Tune(name));
        }
        self.tunes.push(tune);
        Ok(())
    }

    /// The registered tunes, in the order they were registered.
    pub fn tunes(&self) -> &[TuneDef] {
        &self.tunes
    }

    pub fn tune(&self, name: &str) -> Option<&TuneDef> {
        self.tunes.iter().find(|tune| tune.name() == name)
    }

    /// Whether a block of `kind` takes tune `name`: what its type's
    /// policy says; a type nobody registered takes every tune.
    pub fn takes_tune(&self, kind: &BlockKind, name: &str) -> bool {
        self.get(kind).is_none_or(|schema| schema.tunes.takes(name))
    }

    /// The registered tunes a block of `kind` takes, in order.
    pub fn tunes_of<'a>(&'a self, kind: &'a BlockKind) -> impl Iterator<Item = &'a TuneDef> + 'a {
        self.tunes.iter().filter(move |tune| self.takes_tune(kind, tune.name()))
    }
}
