pub const UNDO_MAX: usize = 10;
const UNDO_MAX_BYTES: usize = 256 << 20;

pub struct Edits {
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
    saved_at: Option<usize>,
}

impl Default for Edits {
    fn default() -> Self {
        Edits {
            undo: Vec::new(),
            redo: Vec::new(),
            saved_at: Some(0),
        }
    }
}

impl Edits {
    pub fn dirty(&self) -> bool {
        self.saved_at != Some(self.undo.len())
    }

    pub fn record(&mut self, before: Vec<u8>) {
        if self.saved_at.is_some_and(|s| s > self.undo.len()) {
            self.saved_at = None;
        }
        self.redo.clear();
        self.undo.push(before);
        self.trim(UNDO_MAX_BYTES);
    }

    fn trim(&mut self, max_bytes: usize) {
        let mut bytes: usize = self.undo.iter().map(Vec::len).sum();
        while self.undo.len() > UNDO_MAX || (self.undo.len() > 1 && bytes > max_bytes) {
            bytes -= self.undo.remove(0).len();
            self.saved_at = self.saved_at.and_then(|s| s.checked_sub(1));
        }
    }

    pub fn undo(&mut self, current: Vec<u8>) -> Option<Vec<u8>> {
        let prev = self.undo.pop()?;
        self.redo.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: Vec<u8>) -> Option<Vec<u8>> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        Some(next)
    }

    pub fn mark_saved(&mut self) {
        self.saved_at = Some(self.undo.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(n: u8) -> Vec<u8> {
        vec![n]
    }

    /// REQ-ANN-190, REQ-PGE-140, REQ-FRM-180
    #[test]
    fn undo_and_redo_walk_the_states() {
        let mut e = Edits::default();
        e.record(v(0));
        e.record(v(1));
        assert_eq!(e.undo(v(2)), Some(v(1)));
        assert_eq!(e.undo(v(1)), Some(v(0)));
        assert_eq!(e.undo(v(0)), None);
        assert_eq!(e.redo(v(0)), Some(v(1)));
        assert_eq!(e.redo(v(1)), Some(v(2)));
        assert_eq!(e.redo(v(2)), None);
    }

    #[test]
    fn a_new_edit_drops_redo() {
        let mut e = Edits::default();
        e.record(v(0));
        e.undo(v(1));
        e.record(v(0));
        assert_eq!(e.redo(v(2)), None);
    }

    /// REQ-PLT-70, REQ-NFR-70
    #[test]
    fn dirty_follows_the_saved_state() {
        let mut e = Edits::default();
        assert!(!e.dirty());
        e.record(v(0));
        assert!(e.dirty());
        e.mark_saved();
        assert!(!e.dirty());
        e.undo(v(1));
        assert!(e.dirty());
        e.redo(v(0));
        assert!(!e.dirty());
    }

    #[test]
    fn an_edit_after_undo_past_the_saved_state_stays_dirty() {
        let mut e = Edits::default();
        e.record(v(0));
        e.record(v(1));
        e.mark_saved();
        e.undo(v(2));
        e.undo(v(1));
        e.record(v(0));
        e.record(v(9));
        assert!(e.dirty());
    }

    /// REQ-NFR-50
    #[test]
    fn large_snapshots_are_dropped_oldest_first_but_the_last_one_stays() {
        let mut e = Edits {
            undo: vec![vec![0; 4], vec![1; 4], vec![2; 4]],
            ..Edits::default()
        };
        e.trim(9);
        assert_eq!(e.undo, vec![vec![1; 4], vec![2; 4]]);
        e.trim(1);
        assert_eq!(e.undo, vec![vec![2; 4]]);
    }

    #[test]
    fn trimming_the_oldest_snapshot_keeps_dirty_correct() {
        let mut e = Edits::default();
        for i in 0..=UNDO_MAX as u8 {
            e.record(v(i));
        }
        assert!(e.dirty());
        e.mark_saved();
        e.record(v(99));
        assert!(e.dirty());
        e.undo(v(100));
        assert!(!e.dirty());
    }
}
