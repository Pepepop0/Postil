//! Parsed blocks kept per source text: reading mode re-renders on every frame (a card being
//! resized renders at a new width each time) but only parses when the source changed.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use super::{Block, parse};

/// Sources kept before the cache starts over.
const CAPACITY: usize = 128;

#[derive(Default)]
pub struct BlockCache {
    entries: RefCell<HashMap<String, Rc<Vec<Block>>>>,
    parses: Cell<usize>,
}

impl BlockCache {
    pub fn blocks(&self, source: &str) -> Rc<Vec<Block>> {
        if let Some(blocks) = self.entries.borrow().get(source) {
            return blocks.clone();
        }
        self.parses.set(self.parses.get() + 1);
        let blocks = Rc::new(parse(source));
        let mut entries = self.entries.borrow_mut();
        if entries.len() >= CAPACITY {
            entries.clear();
        }
        entries.insert(source.to_string(), blocks.clone());
        blocks
    }

    /// How many times a source had to be parsed.
    pub fn parses(&self) -> usize {
        self.parses.get()
    }
}
