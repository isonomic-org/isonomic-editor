# Live editing in an app

Several people, and agents, edit one document at once. The app supplies a **transport**, which carries bytes to every other member of a channel; the editor does the rest. How it works is B45 in [`spec/live.md`](spec/live.md).

`cargo run -p live` opens two windows on one document, with an agent that writes in it.

## Joining a channel

Implement `live::Transport` over the app's connection, call `Editor::link`, and give the link each frame that arrives:

```rust
use std::sync::mpsc::Sender;

use isonomic_editor::live::{Link, LinkState, Transport};
use isonomic_editor::ui::{App, Subscription};
use isonomic_editor::Editor;

/// Hands frames to the thread that owns the connection.
struct Connection(Sender<Vec<u8>>);

impl Transport for Connection {
    fn send(&self, frame: Vec<u8>) {
        // A frame lost here is sent again.
        let _ = self.0.send(frame);
    }

    fn frame_budget(&self) -> usize {
        64 * 1024
    }
}

fn join(editor: &Editor, out: Sender<Vec<u8>>, cx: &mut App) -> (Link, Subscription) {
    let link = editor.link(Connection(out), "Ada", cx);
    let told = link.subscribe(cx, |state, _cx| {
        if state == LinkState::Behind {
            // Show that this window is catching up.
        }
    });
    (link, told)
}

/// Called on the main thread for each frame the connection brings.
fn arrived(link: &Link, frame: &[u8], cx: &mut App) {
    link.receive(frame, cx);
}
# fn main() {}
```

- **Every member needs its own replica number**, never used again for that document (`Options::new`), and must hold the same document: open it from another member's saved bytes, or start with `Editor::new`, which fills from the channel. `Editor::from_markdown` twice gives two documents, whose blocks would both be kept.
- **A frame goes to all the other members.** Frames may be lost, repeated or reordered. A frame that comes back to its sender is passed over.
- **The link sends what it needs to**, at most once every 16 ms: edits, carets, answers to newcomers. It also tells the others about every 15 s that it is there. Do not forward `Change::Edited` or call `Editor::presence_update` for a linked editor.
- **A break needs nothing special.** When the connection drops, keep the link and drop its frames, or close it and make a new one; what each side did meanwhile is exchanged when frames flow again. Updates made while nobody else is there are not sent to anyone, so an app whose server keeps no updates saves the document itself (`Editor::save`).
- **Leaving.** The link leaves when its last clone is dropped or on `Link::close`: the last edits go out and the caret goes at the others.
- **Trust.** The link believes what it receives. Whether a member may write is for the server to check. No bytes, however bad, damage the document or panic.
- `LinkState` is `Connecting`, `Live`, `Behind` or `Closed`.

`Editor::load` on a linked editor joins again with the loaded document. When that is another document, close the link first: otherwise the two are merged.

## In one process

`live::LocalChannel` joins editors in several windows of one app, and is a transport for tests:

```rust
use isonomic_editor::live::{Link, LocalChannel};
use isonomic_editor::ui::App;
use isonomic_editor::Editor;

fn both(a: &Editor, b: &Editor, cx: &mut App) -> [Link; 2] {
    let channel = LocalChannel::new();
    [channel.join(a, "Ada", cx), channel.join(b, "Ben", cx)]
}
# fn main() {}
```

## Agents

An `Agent` edits without a view, through a replica of its own: its edits are told apart from the person's, and neither undoes the other's. It joins a channel as an editor does, and its caret shows while it writes.

```rust
use isonomic_editor::live::{Agent, Link, LocalChannel};
use isonomic_editor::model::{Position, kinds};
use isonomic_editor::ui::App;
use isonomic_editor::{Editor, Error};

fn start(editor: &Editor, channel: &LocalChannel, cx: &mut App) -> Result<(Agent, Link), Error> {
    let agent = editor.agent("Helper", 3, cx)?;
    let link = channel.join_agent(&agent, cx);
    Ok((agent, link))
}

fn write(agent: &Agent, pieces: &[&str], cx: &mut App) -> Result<(), Error> {
    let block = agent.insert_after(None, kinds::PARAGRAPH, "", cx)?;
    agent.begin(Position::new(block, 0), cx)?;
    for piece in pieces {
        agent.write(piece, cx)?;
    }
    agent.finish(cx);
    Ok(())
}
# fn main() {}
```

What is written between `begin` and `finish` is one undo step of the agent's (`Agent::undo`). The place follows other people's edits; `write` fails once its block is gone.
