//! Read-only evidence from the controls that actually handled the event.
//! Only game-owned names and geometry leave here. Never copy typed text.
use crate::{Press, Ui};
use std::fmt::Write;

impl Ui {
    pub fn diagnostic_screen(&self) -> String { format!("{:?}", self.top()) }

    pub fn diagnostic_layout(&self) -> String {
        let mut out = format!(r#""screen":"{:?}","base":"{:?}","stack":["#, self.top(), self.base);
        for (i, screen) in self.stack.iter().enumerate() {
            if i != 0 { out.push(','); }
            let _ = write!(out, r#""{screen:?}""#);
        }
        out.push_str("],");
        self.nav.describe(&mut out);
        out.push_str(",\"touch\":[");
        for (i, t) in self.touch_regions().iter().enumerate() {
            if i != 0 { out.push(','); }
            let _ = write!(out, r#"{{"name":"{:?}","rect":[{},{},{},{}],"round":{}}}"#, t.what, t.x, t.y, t.w, t.h, t.round);
        }
        let _ = write!(out, r#"],"faults":{},"lines":{},"layers":{},"fade":{}"#, self.log.faults.len(), self.log.lines.len(), self.log.layer, self.black);
        out
    }

    pub(crate) fn begin_diagnostics(&mut self, p: &Press) {
        self.log.lines.clear();
        self.log.faults.clear();
        self.log.layer = 0;
        self.nav.start_observation(p);
    }
}
