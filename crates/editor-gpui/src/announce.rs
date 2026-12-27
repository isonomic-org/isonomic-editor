// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the editor says to assistive technology when something changes
//! that the caret does not show (B15): blocks moved, indented, turned
//! into another type, duplicated or deleted, a menu opened, and what
//! find found. The view draws the latest as a polite live region, a
//! node of its own each time, so a message said twice is said again.
//! The message is its value as well as its name: macOS says a live
//! region's value, and leaves out a node with no size in a list that
//! clips.

use editor_model::{PropValue, Props, kinds};
use ui::base::TestSupportExt as _;
use ui::{
    AnyElement, InteractiveElement as _, IntoElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, accesskit, div, px,
};

use crate::EditorState;

/// A message for assistive technology, and its place among them.
#[derive(Clone, Debug, PartialEq)]
pub struct Announcement {
    serial: u64,
    text: SharedString,
}

impl Announcement {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Grows with each message, so the same words twice are two messages.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The live region that says it: a status, polite, with the message
    /// as its name, drawn out of sight.
    pub(crate) fn render(&self) -> AnyElement {
        div()
            .id(("editor-announcement", self.serial as usize))
            .role(Role::Status)
            .aria_label(self.text.clone())
            .a11y_synthetic_children({
                let text = self.text.clone();
                move |builder| said(builder.parent_node(), &text)
            })
            .absolute()
            .size(px(1.))
            .overflow_hidden()
            .test_support()
            .into_any_element()
    }
}

/// Makes `node` a polite live region that says `text`.
fn said(node: &mut accesskit::Node, text: &str) {
    node.set_live(accesskit::Live::Polite);
    node.set_value(text);
}

/// The name of a block type as a person says it, for "Turned into …".
pub fn kind_name(kind: &str, props: &Props) -> String {
    let level = props.get("level").and_then(PropValue::as_int).unwrap_or(1);
    match kind {
        kinds::PARAGRAPH => "text".to_owned(),
        kinds::HEADING => format!("heading {level}"),
        kinds::BULLETED => "bulleted list".to_owned(),
        kinds::NUMBERED => "numbered list".to_owned(),
        kinds::TODO => "to-do".to_owned(),
        kinds::TOGGLE => "toggle".to_owned(),
        other => other.replace(['_', '.'], " "),
    }
}

/// "1 block" or "3 blocks".
pub(crate) fn blocks(count: usize) -> String {
    if count == 1 { "1 block".to_owned() } else { format!("{count} blocks") }
}

impl EditorState {
    /// The latest message for assistive technology.
    pub fn announcement(&self) -> Option<&Announcement> {
        self.announced.as_ref()
    }

    /// Says `text` to assistive technology.
    pub(crate) fn announce(&mut self, text: impl Into<SharedString>) {
        let serial = self.announced.as_ref().map_or(1, |last| last.serial + 1);
        self.announced = Some(Announcement { serial, text: text.into() });
    }

    /// How many blocks the selection moves or changes as a whole.
    pub(crate) fn selected_blocks(&self) -> usize {
        let doc = self.snapshot();
        editor_commands::selection_ranges(&doc, &self.selection).len().max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_the_live_regions_value() {
        use accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};
        let mut status = Node::new(Role::Status);
        status.set_label("Found 3 matches");
        said(&mut status, "Found 3 matches");
        let mut window = Node::new(Role::Window);
        window.set_children(vec![NodeId(1)]);
        let nodes = vec![(NodeId(0), window), (NodeId(1), status)];
        let tree = Some(Tree::new(NodeId(0)));
        let update = TreeUpdate { nodes, tree, tree_id: TreeId::ROOT, focus: NodeId(1) };
        let tree = accesskit_consumer::Tree::new(update, true);
        let read = tree.state().focus().expect("the region");
        assert_eq!(read.live(), accesskit::Live::Polite);
        assert_eq!(read.value().as_deref(), Some("Found 3 matches"));
    }

    #[test]
    fn names_of_types() {
        let two = Props::from([("level".to_owned(), PropValue::Int(2))]);
        assert_eq!(kind_name(kinds::HEADING, &two), "heading 2");
        assert_eq!(kind_name(kinds::QUOTE, &Props::new()), "quote");
        assert_eq!(kind_name("app.task_card", &Props::new()), "app task card");
        assert_eq!(blocks(1), "1 block");
        assert_eq!(blocks(4), "4 blocks");
    }
}
