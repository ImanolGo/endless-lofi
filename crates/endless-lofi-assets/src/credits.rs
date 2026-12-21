//! Shared attribution text for the graphical and terminal players.

pub const MARKDOWN: &str = include_str!("../../../CREDITS.md");

#[derive(Clone, Copy)]
pub struct Credit {
    pub asset: &'static str,
    pub title: &'static str,
    pub author: &'static str,
    pub source: &'static str,
    pub license: &'static str,
    pub changes: &'static str,
}

/// Rows in the credited asset table. The first column identifies the asset
/// in a shipped bank or the generated groove data.
pub fn rows() -> impl Iterator<Item = Credit> {
    MARKDOWN.lines().filter_map(|line| {
        let mut cells = line.strip_prefix('|')?.strip_suffix('|')?.split('|');
        let asset = cells.next()?.trim();
        if !asset.starts_with('`') {
            return None;
        }
        Some(Credit {
            asset,
            title: cells.next()?.trim(),
            author: cells.next()?.trim(),
            source: cells.next()?.trim(),
            license: cells.next()?.trim(),
            changes: cells.next()?.trim(),
        })
    })
}
