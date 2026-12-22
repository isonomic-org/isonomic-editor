// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a row tells assistive technology (B15): each block's row is an
//! element with a role and a name. A heading carries its level, a list
//! item its place in its run of items, a to-do its checked state, a
//! toggle whether it is open. The name is the block's text, or the
//! image's or file's name. A table's rows say what they are themselves
//! (`table_roles`).

use editor_model::{PropValue, Props, kinds};
use ui::{Div, Role, SharedString, Stateful, StatefulInteractiveElement as _, accesskit};

/// The most of a block's text a row's name carries.
pub const MOST_NAME_BYTES: usize = 2_000;

/// A row's role and what goes with it.
#[derive(Clone, Debug, PartialEq)]
pub struct RowRole {
    pub role: Role,
    pub name: SharedString,
    /// A heading's level, from one.
    pub level: Option<usize>,
    /// A list item's place in its run of items, from one.
    pub position: Option<usize>,
    /// A to-do's checked state.
    pub checked: Option<bool>,
    /// Whether a toggle shows what is in it.
    pub expanded: Option<bool>,
}

fn int(props: &Props, key: &str) -> Option<i64> {
    props.get(key).and_then(PropValue::as_int)
}

fn text(props: &Props, key: &str) -> Option<String> {
    props.get(key).and_then(PropValue::as_text).map(str::to_owned)
}

/// The start of `text`, at most [`MOST_NAME_BYTES`], cut on a character.
fn cut(text: &str) -> &str {
    let mut end = text.len().min(MOST_NAME_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// What a block's row is to assistive technology, from its type, its
/// properties and its text. `position` is a list item's place in its
/// run, from one; `collapsed` whether a toggle is shut. `None` for a
/// table, whose rows say it themselves.
pub fn row_role(
    kind: &str,
    props: &Props,
    text_of: &str,
    position: usize,
    collapsed: bool,
) -> Option<RowRole> {
    let words = cut(text_of);
    let mut row = RowRole {
        role: Role::Paragraph,
        name: SharedString::from(words.to_owned()),
        level: None,
        position: None,
        checked: None,
        expanded: None,
    };
    match kind {
        kinds::TABLE => return None,
        kinds::PARAGRAPH => {}
        kinds::HEADING => {
            row.role = Role::Heading;
            row.level = Some(int(props, "level").unwrap_or(1).clamp(1, 6) as usize);
        }
        kinds::BULLETED | kinds::NUMBERED => {
            row.role = Role::ListItem;
            row.position = Some(position.max(1));
        }
        kinds::TODO => {
            row.role = Role::CheckBox;
            let checked = props.get("checked").and_then(PropValue::as_bool);
            row.checked = Some(checked.unwrap_or(false));
        }
        kinds::QUOTE => row.role = Role::Blockquote,
        kinds::CODE => row.role = Role::Code,
        kinds::CALLOUT => row.role = Role::Note,
        kinds::TOGGLE => {
            row.role = Role::Group;
            row.expanded = Some(!collapsed);
            // A toggle heading is a heading that opens.
            if let Some(level) = int(props, "level").filter(|level| (1..=3).contains(level)) {
                row.role = Role::Heading;
                row.level = Some(level as usize);
            }
        }
        kinds::DIVIDER => {
            row.role = Role::Splitter;
            row.name = SharedString::new_static("Divider");
        }
        kinds::TABLE_OF_CONTENTS => {
            row.role = Role::Navigation;
            row.name = SharedString::new_static("Table of contents");
        }
        kinds::IMAGE | kinds::FILE | kinds::BOOKMARK => {
            row.role = match kind {
                kinds::IMAGE => Role::Image,
                _ => Role::Link,
            };
            let named = text(props, "name").or_else(|| text(props, "title"));
            let fallback = match kind {
                kinds::IMAGE => "Image",
                kinds::FILE => "File",
                _ => "Bookmark",
            };
            let name = named.or_else(|| text(props, "url")).unwrap_or(fallback.to_owned());
            row.name = SharedString::from(cut(&name).to_owned());
        }
        kinds::EMBED => {
            row.role = Role::Group;
            let named = |key| text(props, key).filter(|name| !name.trim().is_empty());
            let name = named("title").or_else(|| named("engine")).unwrap_or("Embed".to_owned());
            row.name = SharedString::from(cut(&name).to_owned());
        }
        kinds::BUTTON => {
            row.role = Role::Group;
            let label = text(props, "label").filter(|name| !name.trim().is_empty());
            row.name = SharedString::from(cut(&label.unwrap_or("Button".to_owned())).to_owned());
        }
        kinds::SYNCED => {
            row.role = Role::Group;
            row.name = SharedString::new_static("Synced block");
        }
        // An app's type, or one this version does not know.
        _ => row.role = Role::Group,
    }
    Some(row)
}

/// A row's element with its role and what goes with it.
pub(crate) fn with_role(out: Stateful<Div>, row: &RowRole) -> Stateful<Div> {
    let mut out = out.role(row.role);
    if !row.name.is_empty() {
        out = out.aria_label(row.name.clone());
    }
    if let Some(level) = row.level {
        out = out.aria_level(level);
    }
    if let Some(position) = row.position {
        out = out.aria_position_in_set(position);
    }
    if let Some(checked) = row.checked {
        let toggled = if checked { accesskit::Toggled::True } else { accesskit::Toggled::False };
        out = out.aria_toggled(toggled);
    }
    if let Some(expanded) = row.expanded {
        out = out.aria_expanded(expanded);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::{Element as _, InteractiveElement as _, div};

    fn role(kind: &str, text: &str, props: Props, at: usize, shut: bool) -> Option<RowRole> {
        row_role(kind, &props, text, at, shut)
    }

    fn node(row: &RowRole) -> accesskit::Node {
        let element = with_role(div().id("row"), row);
        let mut node = accesskit::Node::new(element.a11y_role().unwrap_or(Role::Unknown));
        element.write_a11y_info(&mut node);
        node
    }

    #[test]
    fn a_heading_has_its_level_and_its_text_as_name() {
        let props = Props::from([("level".to_owned(), PropValue::Int(2))]);
        let row = role(kinds::HEADING, "Plan", props, 0, false).unwrap();
        let node = node(&row);
        assert_eq!(node.role(), Role::Heading);
        assert_eq!(node.level(), Some(2));
        assert_eq!(node.label(), Some("Plan"));
    }

    #[test]
    fn list_items_to_dos_and_toggles_say_their_state() {
        let item = role(kinds::BULLETED, "milk", Props::new(), 3, false).unwrap();
        assert_eq!((node(&item).role(), node(&item).position_in_set()), (Role::ListItem, Some(3)));
        let checked = Props::from([("checked".to_owned(), PropValue::Bool(true))]);
        let todo = role(kinds::TODO, "call", checked, 0, false).unwrap();
        assert_eq!(node(&todo).toggled(), Some(accesskit::Toggled::True));
        let toggle = role(kinds::TOGGLE, "more", Props::new(), 0, true).unwrap();
        assert_eq!((node(&toggle).role(), node(&toggle).is_expanded()), (Role::Group, Some(false)));
    }

    #[test]
    fn other_types_and_long_text() {
        let code = role(kinds::CODE, "fn main() {}", Props::new(), 0, false).unwrap();
        assert_eq!(code.role, Role::Code);
        assert_eq!(role(kinds::QUOTE, "", Props::new(), 0, false).unwrap().role, Role::Blockquote);
        assert!(role(kinds::TABLE, "", Props::new(), 0, false).is_none());
        let long = "é".repeat(MOST_NAME_BYTES);
        let row = role(kinds::PARAGRAPH, &long, Props::new(), 0, false).unwrap();
        assert!(row.name.len() <= MOST_NAME_BYTES && long.starts_with(row.name.as_ref()));
        let app = role("app.board", "", Props::new(), 0, false).unwrap();
        assert_eq!(app.role, Role::Group);
    }
}
