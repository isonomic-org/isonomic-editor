use loro::*;
fn main() {
    let a = LoroDoc::new(); a.set_peer_id(1).unwrap();
    let tree = a.get_tree("blocks");
    let node = tree.create(TreeParentId::Root).unwrap();
    let meta = tree.get_meta(node).unwrap();
    let plain = meta.insert_container("text", LoroText::new()).unwrap();
    plain.insert(0, "p").unwrap();
    let t = meta.ensure_mergeable_map("cells").unwrap().ensure_mergeable_text("k").unwrap();
    t.insert(0, "0.1").unwrap();
    a.commit();
    let mut undo = UndoManager::new(&a); undo.set_merge_interval(0);
    let b = LoroDoc::new(); b.set_peer_id(2).unwrap();
    b.import(&a.export(ExportMode::Snapshot).unwrap()).unwrap();
    tree.delete(node).unwrap(); a.commit();
    let bm = b.get_tree("blocks").get_meta(node).unwrap();
    let bt = match bm.get("cells").unwrap() { ValueOrContainer::Container(Container::Map(m)) => match m.get("k").unwrap() { ValueOrContainer::Container(Container::Text(t)) => t, _ => panic!() }, _ => panic!() };
    bt.insert(0, "typed ").unwrap();
    let bp = match bm.get("text").unwrap() { ValueOrContainer::Container(Container::Text(t)) => t, _ => panic!() };
    bp.insert(0, "typed ").unwrap();
    b.commit();
    let order = std::env::args().nth(1).is_some();
    if !order { a.import(&b.export(ExportMode::Snapshot).unwrap()).unwrap(); }
    println!("a before undo: cell {:?} plain {:?}", t.to_string(), plain.to_string());
    println!("undo {:?}", undo.undo());
    if order { a.import(&b.export(ExportMode::Snapshot).unwrap()).unwrap(); }
    let meta2 = tree.get_meta(node).unwrap();
    let cells = meta2.get("cells");
    println!("after undo deleted={:?} cells slot {:?}", tree.is_node_deleted(&node), cells.is_some());
    println!("cell {:?} plain {:?}", t.to_string(), plain.to_string());
    println!("deep {:?}", meta2.get_deep_value());
}
