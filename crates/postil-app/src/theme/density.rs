//! How tall list rows are: comfortable (the default) or compact.

/// How many lines of text a row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowLines {
    One,
    Two,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

impl Density {
    pub fn row_height(self, lines: RowLines) -> f32 {
        match (self, lines) {
            (Self::Comfortable, RowLines::One) => 36.0,
            (Self::Comfortable, RowLines::Two) => 44.0,
            (Self::Compact, RowLines::One) => 32.0,
            (Self::Compact, RowLines::Two) => 40.0,
        }
    }
}
