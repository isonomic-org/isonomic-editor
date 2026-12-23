// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A set of block specs: the standard set and an app's own (B23). It
//! gives the registry a document is made with and the insert menu's
//! entries. It is checked when it is made and never changes after, so
//! many editors share one.

use std::sync::Arc;

use editor_model::{Duplicate, Migrate, Props, RegisterError, Registry, names};

use crate::{BlockSpec, MenuEntry, search_rows, standard};

/// The block types an editor knows: the standard set, then the app's.
#[derive(Clone)]
pub struct Specs {
    specs: Arc<Vec<Box<dyn BlockSpec>>>,
    registry: Arc<Registry>,
    /// The app types' readable forms.
    forms: editor_formats::FormSet,
    /// The app types' input rules, checked.
    rules: Arc<Vec<editor_commands::InputRule>>,
    /// Rows of the insert menu besides the types' own.
    rows: Arc<Vec<MenuEntry>>,
}

impl std::fmt::Debug for Specs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.specs.iter().map(|spec| spec.name()).collect();
        f.debug_struct("Specs").field("types", &names).finish()
    }
}

impl Specs {
    /// The standard set alone.
    pub fn standard() -> Self {
        let specs = standard();
        let registry = Arc::new(crate::registry_of(&specs));
        Self {
            specs: Arc::new(specs),
            registry,
            forms: Default::default(),
            rules: Arc::default(),
            rows: Arc::default(),
        }
    }

    /// The standard set and `app`'s specs, or the first fault: an app
    /// type whose name is not an app's name (`namespace.name`, B23), a
    /// type registered twice, a fault in a schema
    /// ([`Registry::register`]), a menu entry of an app spec that
    /// inserts another type, or an input rule refused
    /// ([`RegisterError::Rule`]). A menu entry's property that does not fit
    /// its definition is kept and reads as the default.
    pub fn with(app: Vec<Box<dyn BlockSpec>>) -> Result<Self, RegisterError> {
        Self::with_tunes(app, Vec::new())
    }

    /// As [`Specs::with`], with an app's own `tunes`, each named by the
    /// rule for an app's names and checked ([`Registry::register_tune`]).
    pub fn with_tunes(
        app: Vec<Box<dyn BlockSpec>>,
        tunes: Vec<editor_model::TuneDef>,
    ) -> Result<Self, RegisterError> {
        let mut specs = Self::with_types(app)?;
        let registry = Arc::make_mut(&mut specs.registry);
        for tune in tunes {
            if !names::is_app_name(tune.name()) {
                return Err(RegisterError::Tune(tune.name().to_owned()));
            }
            registry.register_tune(tune)?;
        }
        Ok(specs)
    }

    fn with_types(app: Vec<Box<dyn BlockSpec>>) -> Result<Self, RegisterError> {
        let mut specs = standard();
        let mut registry = crate::try_registry_of(&specs)?;
        let mut rules: Vec<editor_commands::InputRule> = Vec::new();
        for spec in &app {
            let schema = spec.schema();
            let kind = schema.kind.as_str().to_owned();
            if !names::is_app_name(&kind) || spec.name() != kind {
                return Err(RegisterError::Name(kind));
            }
            if spec.menu().iter().any(|entry| entry.kind != kind) {
                return Err(RegisterError::Menu(kind));
            }
            let own = spec.rules();
            if own.len() > editor_commands::MOST_RULES {
                return Err(RegisterError::Rule(kind));
            }
            for rule in own {
                let taken = rules.iter().any(|other| rule.overlaps(&other.prefix));
                if rule.kind.as_str() != kind || !rule.prefix_fits() || taken {
                    return Err(RegisterError::Rule(kind));
                }
                rules.push(rule);
            }
            registry.register(schema)?;
        }
        let first_app = specs.len();
        specs.extend(app);
        let specs = Arc::new(specs);
        // A type past its first version reads older blocks through its
        // spec's migration.
        for at in first_app..specs.len() {
            let schema = specs[at].schema();
            let all = specs.clone();
            let duplicate = Duplicate(Arc::new(move |props: &mut Props| all[at].duplicate(props)));
            registry.set_duplicate(&schema.kind, duplicate);
            if schema.version > 1 {
                let all = specs.clone();
                let migrate = Migrate(Arc::new(move |from, props| all[at].migrate(from, props)));
                registry.set_migrate(&schema.kind, migrate);
            }
        }
        let forms = app_forms(&specs[first_app..]);
        let (registry, rules) = (Arc::new(registry), Arc::new(rules));
        Ok(Self { specs, registry, forms, rules, rows: Arc::default() })
    }

    /// These types with `rows` in the insert menu too, after the types'
    /// own: how a standard type gets a row for something only the app
    /// has, as an embed of one of its engines (B50).
    pub fn with_rows(mut self, rows: Vec<MenuEntry>) -> Self {
        self.rows = Arc::new(rows);
        self
    }

    /// These types but for the standard type `kind`: a document made with
    /// them keeps a block of it as one of a type it does not know, and no
    /// menu has it. A shared document is without synced blocks (B53).
    pub fn without(&self, kind: &str) -> Self {
        let mut specs = self.clone();
        Arc::make_mut(&mut specs.registry).unregister(kind);
        specs.rows = Arc::new(self.rows.iter().filter(|row| row.kind != kind).cloned().collect());
        specs
    }

    /// Whether `other` is this very set, made once and cloned.
    pub fn same(&self, other: &Specs) -> bool {
        Arc::ptr_eq(&self.specs, &other.specs)
    }

    /// The registry a document of these types is made with.
    pub fn registry(&self) -> Arc<Registry> {
        self.registry.clone()
    }

    /// The app types' readable forms, for the writers that take them.
    pub fn forms(&self) -> &editor_formats::FormSet {
        &self.forms
    }

    /// The app types' input rules, tried after the standard ones.
    pub fn rules(&self) -> &[editor_commands::InputRule] {
        &self.rules
    }

    /// Every spec, the standard set first.
    pub fn all(&self) -> &[Box<dyn BlockSpec>] {
        &self.specs
    }

    /// The insert menu's entries that match `query`, best first.
    pub fn search(&self, query: &str) -> Vec<MenuEntry> {
        let own = self.specs.iter().flat_map(|spec| spec.menu());
        search_rows(own.chain(self.rows.iter().cloned()), query)
    }
}

impl Default for Specs {
    fn default() -> Self {
        Self::standard()
    }
}

/// The forms the app's specs give, by type.
fn app_forms(app: &[Box<dyn BlockSpec>]) -> editor_formats::FormSet {
    let given = app.iter().filter_map(|spec| Some((spec.schema().kind, spec.forms()?)));
    editor_formats::FormSet::new(given.collect())
}
