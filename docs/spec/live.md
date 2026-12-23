# Isonomic Editor: Live editing

## B45. Live editing

Several editors and agents edit one document at the same time, each on a replica of its own. The replicas meet on a **channel**: anything that carries bytes from one member to all the others. The editor owns what is said on it; a transport only moves the bytes and knows nothing of documents. The adapter over the SDK's documents interface (request S1) is such a transport.

**The session.** `editor_store::SyncSession` stands beside one `Store`. `receive` takes in a frame and returns what the caller has to act on: an update to merge, presence, a checkpoint, or a replica that joined. `flush` returns the frames to send now, and `next_flush` says when to flush next if nothing happens before. The session holds no reference to the store, reads no clock and starts no timer; times are milliseconds the caller passes in.

**The link.** `isonomic_editor::live` puts a session beside an editor or an agent: `Editor::link(transport, name)` gives a `Link`, which flushes after an edit, a move of the caret or a received frame, at most once every 16 ms, and otherwise when the session asks. A `Transport` is two methods, `send` and `frame_budget`; what arrives goes to `Link::receive`. The link sends presence whenever the caret moves, again every 10 s, and to newcomers, and takes a caret away after 25 s without word. Closing or dropping it sends what is left and says goodbye, which takes this caret away at the others. `live::Agent` is an agent's session for an app, and `live::LocalChannel` a channel inside one process. The guide is [`../live.md`](../live.md).

**What is said.**

| Message | Holds | When |
|---|---|---|
| Hello | the sender's version | on joining, and when it knows it is missing edits; the others answer with an ack and with what it lacks |
| Ack | the sender's version | after taking in an update or a hello, and every 15 s |
| Update | the sender's version and an export | when anyone lacks edits this replica has |
| Presence | presence bytes (B5) | when the caller gives them, after the update being sent; sent once |
| Checkpoint | a named version | when the caller gives one; sent once |
| Goodbye | nothing | on leaving, so the others stop waiting for it |

**Nothing depends on one message arriving.** A session keeps the version each peer last reported and what it would have if everything sent had arrived. It sends from the oldest of the latter. A peer that has not reported an update within a second is taken not to have it and is sent it again, then after two seconds, doubling to 16. A session that hears of a version it does not hold says hello after a second. Updates merge in any order and any number of times. A peer not heard from for 50 seconds is forgotten; it says what it has when it returns.

An update on the channel is taken to have reached everyone, so whoever receives it does not pass it on. When its sender leaves before a peer got it, that peer's reports show it, and any other member sends it.

**Frames.** A message is cut into frames of the size the transport gives (256 KiB when it names none, never under 1 KiB), so also hellos and presence fit a small wire. Each frame has the sending replica, the message's ID, its place and the number of parts. The ID is a hash of the whole message: a damaged message, or parts of two, are found when put together and dropped, and a message sent again fills the parts the first lost. The byte layout is in `crates/editor-store/src/sync/frames.rs`, with a version byte first.

**Pacing.** The caller flushes at most once per drawn frame. All edits since the last flush go as one update. A flush sends at most one part of an update, so a large one never holds up drawing; edits made meanwhile follow it together.

**Limits** (B19). A message holds at most 64 MiB and 70,000 parts; at most four unfinished messages are kept for one sender and 128 MiB for all, and one that gets no new part for five seconds is dropped. An update too large to send is not sent, and the state says behind: such a replica starts from a saved document. At most 1,024 peers are tracked.

**A compacted document.** A replica that lacks history compacted away (B5) is sent the whole document. One that holds nothing yet takes it; one with edits older than the cut cannot merge it and has to load the document again.

**State.** *Connecting* until the first answer, or the second hello when nobody is there; *live*; or *behind*, when edits known to exist have not arrived or a peer is being sent an update again.

**Trust.** A frame names its sender, and the session believes it: whether that member may write is for the transport to check. Whatever a member says, the document stays valid and the others stay in step.
