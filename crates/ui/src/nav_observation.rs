use super::*;
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Observation {
    old: Vec<Node>, grab: Option<Id>, pub(super) winner: Option<Id>, used: Option<Id>,
    pointer: Option<(f32, f32)>, stale: bool, generation: u64,
}

fn rect(r: R) -> [f32; 4] { [r.x, r.y, r.w, r.h] }
fn controls(out: &mut String, nodes: &[Node]) {
    out.push('[');
    for (i, n) in nodes.iter().enumerate() {
        if i != 0 { out.push(','); }
        let _ = write!(out, r#"{{"id":{},"at":{:?},"seen":{:?},"slider":{},"source":"{}:{}"}}"#,
            n.id, rect(n.at), rect(n.seen), n.slides, n.source.file().rsplit(['/', char::from(92)]).next().unwrap_or("ui"), n.source.line());
    }
    out.push(']');
}

impl Nav {
    pub(crate) fn start_observation(&mut self, p: &Press) {
        let o = &mut self.observed;
        o.generation += 1;
        o.old.clear();
        o.grab = self.grab;
        o.winner = None;
        o.used = None;
        o.pointer = p.pointer;
        o.stale = self.stale;
    }

    // Before an action can open a screen and clear both lists.
    pub(crate) fn observe_input(&mut self) {
        self.observed.old.clone_from(&self.last);
        self.observed.used = self.go;
    }

    pub(crate) fn describe(&self, out: &mut String) {
        let o = &self.observed;
        let id = |x: Option<Id>| x.map_or(-1, i64::from);
        let _ = write!(out, r#""layout":{},"focus":{},"captured":{},"grab":{},"winner":{},"accepted":{},"stale":{},"previous":"#,
            o.generation, self.focus, id(o.grab), id(self.grab), id(o.winner), id(o.used), o.stale);
        controls(out, &o.old);
        out.push_str(",\"controls\":");
        controls(out, &self.nodes);
        out.push_str(",\"candidates\":[");
        if let Some(at) = o.pointer {
            for (i, n) in o.old.iter().rev().filter(|n| n.seen.has(at)).enumerate() {
                if i != 0 { out.push(','); }
                let _ = write!(out, "{}", n.id);
            }
        }
        out.push(']');
    }
}

#[test]
fn the_previous_clipped_control_owns_the_tap() {
    let mut nav = Nav::default();
    let r = crate::draw::r;
    let p = Press { pointer: Some((7., 8.)), down_now: true, up_now: true, ..Press::default() };
    nav.item(1, r(0., 0., 10., 10.), None);
    nav.item(2, r(0., 0., 10., 10.), Some(r(0., 0., 5., 5.)));
    nav.start_observation(&p);
    nav.begin(&p);
    nav.observe_input();
    nav.enter(3);
    assert_eq!(nav.observed.winner, Some(1));
    assert_eq!(nav.observed.used, Some(1));
    assert_eq!(nav.observed.old.len(), 2);
}
