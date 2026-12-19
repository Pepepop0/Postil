//! Sorting, filtering and grouping the cached notes for the list view.

use std::cmp::Ordering;

use crate::clock::Local;
use crate::meta::{PALETTE, Sort};
use crate::record::Rec;
use crate::store::Store;
use crate::text::fold;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    NoFolder,
    Folder(String),
}

pub struct Counts {
    pub all: usize,
    pub no_folder: usize,
    pub archived: usize,
    pub folders: Vec<usize>,
    /// Palette colors in use by at least one note, with their note counts.
    pub colors: Vec<(&'static str, usize)>,
}

pub struct Group<'a> {
    pub label: Option<String>,
    pub recs: Vec<&'a Rec>,
}

const PINNED_LABEL: &str = "Fixadas";

fn compare(sort: Sort, a: &Rec, b: &Rec) -> Ordering {
    let by_sort = match sort {
        Sort::Recentes => b.modified.cmp(&a.modified),
        Sort::Nome => a.key.cmp(&b.key),
        Sort::Criacao => b.meta.created.cmp(&a.meta.created),
        Sort::Manual => a
            .meta
            .order
            .cmp(&b.meta.order)
            .then(b.modified.cmp(&a.modified)),
    };
    b.meta
        .pinned
        .cmp(&a.meta.pinned)
        .then(by_sort)
        .then_with(|| a.key.cmp(&b.key))
        .then_with(|| a.file.cmp(&b.file))
}

impl Rec {
    /// The moment that places the note in a day group: creation for `criação`, else modification.
    pub fn time_for(&self, sort: Sort) -> u64 {
        if sort == Sort::Criacao {
            return self.meta.created;
        }
        self.modified
    }

    fn in_scope(&self, filter: &Filter) -> bool {
        match filter {
            Filter::All => true,
            Filter::NoFolder => self.meta.folder.is_none(),
            Filter::Folder(id) => self.meta.folder.as_deref() == Some(id),
        }
    }

    fn has_color(&self, color: Option<&str>) -> bool {
        color.is_none_or(|color| self.meta.color.as_deref() == Some(color))
    }

    /// Every term must appear in the title or the text.
    fn matches(&self, terms: &[String]) -> bool {
        let missing: Vec<&String> = terms
            .iter()
            .filter(|term| !self.key.contains(term.as_str()))
            .collect();
        if missing.is_empty() {
            return true;
        }
        let body = fold(&self.body);
        missing.iter().all(|term| body.contains(term.as_str()))
    }
}

impl Store {
    /// All notes, pinned first, in the given order.
    pub fn sorted(&self, sort: Sort) -> Vec<&Rec> {
        let mut recs: Vec<&Rec> = self.notes.values().collect();
        recs.sort_by(|a, b| compare(sort, a, b));
        recs
    }

    /// The notes of one scope and color that match `query`, in display order.
    pub fn visible(&self, filter: &Filter, color: Option<&str>, query: &str) -> Vec<&Rec> {
        let folded = fold(query);
        let terms: Vec<String> = folded.split_whitespace().map(str::to_owned).collect();
        let mut recs = self.sorted(self.sort);
        recs.retain(|rec| rec.in_scope(filter) && rec.has_color(color) && rec.matches(&terms));
        recs
    }

    pub fn counts(&self) -> Counts {
        let in_folder = |id: &str| {
            self.notes
                .values()
                .filter(|rec| rec.meta.folder.as_deref() == Some(id))
                .count()
        };
        Counts {
            all: self.notes.len(),
            no_folder: self
                .notes
                .values()
                .filter(|r| r.meta.folder.is_none())
                .count(),
            archived: self.archive.len(),
            folders: self.folders.iter().map(|f| in_folder(&f.id)).collect(),
            colors: self.colors_in_use(),
        }
    }

    fn colors_in_use(&self) -> Vec<(&'static str, usize)> {
        let counted = PALETTE.iter().map(|&color| {
            let count = self
                .notes
                .values()
                .filter(|rec| rec.meta.color.as_deref() == Some(color))
                .count();
            (color, count)
        });
        counted.filter(|&(_, count)| count > 0).collect()
    }

    /// Whether the list shows day groups (so its order is the date, not the user's).
    pub fn grouped_by_day(&self) -> bool {
        self.day_grouping && self.sort.is_chronological()
    }

    /// Archived notes, most recently modified first.
    pub fn archived_sorted(&self) -> Vec<&Rec> {
        let mut recs: Vec<&Rec> = self.archive.values().collect();
        recs.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.file.cmp(&b.file))
        });
        recs
    }
}

/// Splits sorted notes into `Fixadas` and one group per local day. Name and manual sorting
/// are not chronological, so they stay in a single unlabeled group.
pub fn by_day<'a>(recs: &[&'a Rec], sort: Sort, local: Local) -> Vec<Group<'a>> {
    if !sort.is_chronological() {
        return vec![Group {
            label: None,
            recs: recs.to_vec(),
        }];
    }
    let mut groups: Vec<Group<'a>> = Vec::new();
    for rec in recs {
        let label = if rec.meta.pinned {
            PINNED_LABEL.to_owned()
        } else {
            local.day_label(rec.time_for(sort))
        };
        match groups.last_mut() {
            Some(group) if group.label.as_deref() == Some(label.as_str()) => group.recs.push(rec),
            _ => groups.push(Group {
                label: Some(label),
                recs: vec![rec],
            }),
        }
    }
    groups
}
