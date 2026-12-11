use tui_input::{Input, InputRequest};

use crate::{
    unicode::{CodePoint, Plane, UnicodeBlock, UnicodeDatabase, plane::PlaneRange},
    viewport::ListViewport,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowseLevel {
    Plane,
    Range,
    Block,
    CodePointTable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableSource {
    Range,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowseMove {
    Up,
    Down,
    Left,
    Right,
    LargeBackward,
    LargeForward,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowseTarget {
    Browser,
    Inspector,
}

#[derive(Debug, Clone)]
pub struct BrowseState {
    entry_level: BrowseLevel,
    level: BrowseLevel,
    cursor: CodePoint,
    block_index: usize,
    block_filter: Option<BlockFilter>,
    table_source: TableSource,
    plane_viewport: ListViewport,
    range_viewport: ListViewport,
    block_viewport: ListViewport,
    table_viewport: ListViewport,
}

#[derive(Debug, Clone)]
struct BlockFilter {
    input: Input,
    editing: bool,
    blocks: Vec<UnicodeBlock>,
    cursor_before_edit: CodePoint,
    unfiltered_block_index: usize,
    viewport: ListViewport,
}

impl BrowseState {
    pub fn at(level: BrowseLevel, cursor: CodePoint) -> Self {
        let block = UnicodeDatabase::block_at_or_after(cursor)
            .expect("the final Unicode block includes the last code point");
        Self {
            entry_level: level,
            level,
            cursor: if level == BrowseLevel::Block && !block.contains(cursor) {
                block.start()
            } else {
                cursor
            },
            block_index: block.index(),
            block_filter: None,
            table_source: TableSource::Range,
            plane_viewport: ListViewport::default(),
            range_viewport: ListViewport::default(),
            block_viewport: ListViewport::default(),
            table_viewport: ListViewport::default(),
        }
    }

    pub fn in_block(cursor: CodePoint) -> Option<Self> {
        UnicodeDatabase::block_containing(cursor)?;
        let mut state = Self::at(BrowseLevel::Block, cursor);
        state.advance();
        Some(state)
    }

    pub const fn level(&self) -> BrowseLevel {
        self.level
    }

    pub const fn cursor(&self) -> CodePoint {
        self.cursor
    }

    pub fn selected_block(&self) -> Option<UnicodeBlock> {
        if self.level == BrowseLevel::Block && self.block_filter.is_some() {
            return self
                .block_selected_index()
                .and_then(|index| self.block_item(index));
        }
        (self.level == BrowseLevel::Block || self.table_source == TableSource::Block)
            .then(|| UnicodeDatabase::block(self.block_index))
            .flatten()
    }

    pub fn table_page(&self) -> Option<(CodePoint, CodePoint)> {
        (self.level == BrowseLevel::CodePointTable).then(|| match self.table_source {
            TableSource::Range => {
                let range = PlaneRange::for_code_point(self.cursor);
                (range.start(), range.end())
            }
            TableSource::Block => {
                let block = self.block();
                let start = block.start().value()
                    + ((self.cursor.value() - block.start().value()) / 256) * 256;
                let end = (start + 255).min(block.end().value());
                (valid_code_point(start), valid_code_point(end))
            }
        })
    }

    pub fn is_block_table(&self) -> bool {
        self.level == BrowseLevel::CodePointTable && self.table_source == TableSource::Block
    }

    pub fn block_filter(&self) -> Option<&Input> {
        self.block_filter.as_ref().map(|filter| &filter.input)
    }

    pub fn is_editing_block_filter(&self) -> bool {
        self.block_filter
            .as_ref()
            .is_some_and(|filter| filter.editing)
    }

    pub fn block_count(&self) -> usize {
        self.block_filter.as_ref().map_or_else(
            || UnicodeDatabase::blocks().len(),
            |filter| filter.blocks.len(),
        )
    }

    pub fn block_item(&self, index: usize) -> Option<UnicodeBlock> {
        match &self.block_filter {
            Some(filter) => filter.blocks.get(index).copied(),
            None => UnicodeDatabase::block(index),
        }
    }

    pub fn open_block_filter(&mut self) {
        if self.level != BrowseLevel::Block {
            return;
        }
        let selected = self.selected_block();
        if let Some(filter) = self.block_filter.as_mut() {
            if !filter.editing && selected.is_some() {
                filter.cursor_before_edit = self.cursor;
            }
            filter.editing = true;
            return;
        }
        self.block_filter = Some(BlockFilter {
            input: Input::default(),
            editing: true,
            blocks: UnicodeDatabase::blocks().collect(),
            cursor_before_edit: self.cursor,
            unfiltered_block_index: self.block_index,
            viewport: ListViewport::default(),
        });
    }

    pub fn apply_block_filter(&mut self) {
        if self.level != BrowseLevel::Block {
            return;
        }
        let Some(filter) = self.block_filter.as_mut() else {
            return;
        };
        if filter
            .input
            .value()
            .trim_matches(|character: char| character.is_ascii_whitespace())
            .is_empty()
        {
            self.close_block_filter();
        } else {
            filter.editing = false;
        }
    }

    pub fn close_block_filter(&mut self) {
        if self.level != BrowseLevel::Block {
            return;
        }
        let selected = self.selected_block();
        if let Some(filter) = self.block_filter.take() {
            if filter.editing || selected.is_none() {
                self.cursor = filter.cursor_before_edit;
            }
            self.block_index = UnicodeDatabase::block_containing(self.cursor)
                .expect("the retained cursor belongs to a block")
                .index();
            self.ensure_current_item_visible();
        }
    }

    pub fn edit_block_filter(&mut self, request: InputRequest) {
        if self.level != BrowseLevel::Block || !self.is_editing_block_filter() {
            return;
        }
        let selected = self.selected_block();
        let Some(filter) = self.block_filter.as_mut() else {
            return;
        };
        if !filter
            .input
            .handle(request)
            .is_some_and(|change| change.value)
        {
            return;
        }
        let query = filter
            .input
            .value()
            .trim_matches(|character: char| character.is_ascii_whitespace())
            .to_ascii_lowercase();
        filter.blocks = UnicodeDatabase::blocks()
            .filter(|block| block.name().to_ascii_lowercase().contains(&query))
            .collect();
        let selected = selected.filter(|block| filter.blocks.contains(block));
        if selected.is_none()
            && let Some(block) = filter.blocks.first()
        {
            self.block_index = block.index();
            self.cursor = block.start();
        }
        self.ensure_current_item_visible();
    }

    pub fn resize_list_viewports(&mut self, height: usize) {
        self.plane_viewport.resize(
            height,
            usize::from(Plane::for_code_point(self.cursor).number()),
            Plane::COUNT,
        );
        self.range_viewport.resize(
            height,
            usize::from(PlaneRange::for_code_point(self.cursor).index()),
            PlaneRange::COUNT_PER_PLANE,
        );
        let unfiltered_index = self
            .block_filter
            .as_ref()
            .map_or(self.block_index, |filter| filter.unfiltered_block_index);
        self.block_viewport
            .resize(height, unfiltered_index, UnicodeDatabase::blocks().len());
        let selected = self.block_selected_index().unwrap_or(0);
        if let Some(filter) = self.block_filter.as_mut() {
            let height = if filter.editing {
                height.saturating_sub(2)
            } else {
                height
            };
            filter
                .viewport
                .resize(height, selected, filter.blocks.len());
        }
        let table_rows = self.table_row_count();
        self.table_viewport
            .resize(height.saturating_sub(1), self.table_row(), table_rows);
    }

    pub fn visible_list_items(&self) -> Option<std::ops::Range<usize>> {
        match self.level {
            BrowseLevel::Plane => Some(self.plane_viewport.visible_range(Plane::COUNT)),
            BrowseLevel::Range => Some(
                self.range_viewport
                    .visible_range(PlaneRange::COUNT_PER_PLANE),
            ),
            BrowseLevel::Block => Some(match &self.block_filter {
                Some(filter) => filter.viewport.visible_range(filter.blocks.len()),
                None => self
                    .block_viewport
                    .visible_range(UnicodeDatabase::blocks().len()),
            }),
            BrowseLevel::CodePointTable => None,
        }
    }

    pub fn visible_table_rows(&self) -> Option<std::ops::Range<usize>> {
        (self.level == BrowseLevel::CodePointTable)
            .then(|| self.table_viewport.visible_range(self.table_row_count()))
    }

    pub fn advance(&mut self) -> BrowseTarget {
        match self.level {
            BrowseLevel::Plane => {
                self.level = BrowseLevel::Range;
                self.ensure_current_item_visible();
            }
            BrowseLevel::Range => {
                self.table_source = TableSource::Range;
                self.level = BrowseLevel::CodePointTable;
                self.ensure_current_item_visible();
            }
            BrowseLevel::Block => {
                if self.is_editing_block_filter() || self.selected_block().is_none() {
                    return BrowseTarget::Browser;
                }
                self.table_source = TableSource::Block;
                self.level = BrowseLevel::CodePointTable;
                self.ensure_current_item_visible();
            }
            BrowseLevel::CodePointTable => return BrowseTarget::Inspector,
        }
        BrowseTarget::Browser
    }

    pub fn back(&mut self) -> BrowseTarget {
        if self.level == self.entry_level {
            return BrowseTarget::Inspector;
        }
        match self.level {
            BrowseLevel::Plane => return BrowseTarget::Inspector,
            BrowseLevel::Range => {
                self.level = BrowseLevel::Plane;
                self.ensure_current_item_visible();
            }
            BrowseLevel::Block => return BrowseTarget::Inspector,
            BrowseLevel::CodePointTable => {
                self.level = match self.table_source {
                    TableSource::Range => BrowseLevel::Range,
                    TableSource::Block => BrowseLevel::Block,
                };
                self.ensure_current_item_visible();
            }
        }
        BrowseTarget::Browser
    }

    pub fn move_cursor(&mut self, movement: BrowseMove) -> bool {
        if self.level == BrowseLevel::Block && self.is_editing_block_filter() {
            return false;
        }
        let previous = self.cursor;
        self.cursor = match self.level {
            BrowseLevel::Plane => move_plane(self.cursor, movement),
            BrowseLevel::Range => move_range(self.cursor, movement),
            BrowseLevel::Block => self.move_block(movement),
            BrowseLevel::CodePointTable => match self.table_source {
                TableSource::Range => move_table(self.cursor, movement),
                TableSource::Block => move_block_table(self.cursor, movement, self.block()),
            },
        };
        self.ensure_current_item_visible();

        debug_assert!(
            !self.is_block_table() || self.block().contains(self.cursor),
            "block table cursor must remain within the selected block"
        );
        debug_assert!(PlaneRange::for_code_point(self.cursor).contains(self.cursor));
        self.cursor != previous
    }

    fn ensure_current_item_visible(&mut self) {
        match self.level {
            BrowseLevel::Plane => self.plane_viewport.ensure_visible(
                usize::from(Plane::for_code_point(self.cursor).number()),
                Plane::COUNT,
            ),
            BrowseLevel::Range => self.range_viewport.ensure_visible(
                usize::from(PlaneRange::for_code_point(self.cursor).index()),
                PlaneRange::COUNT_PER_PLANE,
            ),
            BrowseLevel::Block => {
                let selected = self.block_selected_index().unwrap_or(0);
                match self.block_filter.as_mut() {
                    Some(filter) => filter
                        .viewport
                        .ensure_visible(selected, filter.blocks.len()),
                    None => self
                        .block_viewport
                        .ensure_visible(selected, UnicodeDatabase::blocks().len()),
                }
            }
            BrowseLevel::CodePointTable => {
                self.table_viewport
                    .ensure_visible(self.table_row(), self.table_row_count());
            }
        }
    }

    fn block(&self) -> UnicodeBlock {
        UnicodeDatabase::block(self.block_index).expect("browser block index is valid")
    }

    fn table_row_count(&self) -> usize {
        self.table_page().map_or(16, |(start, end)| {
            ((end.value() - start.value() + 1) / 16) as usize
        })
    }

    fn table_row(&self) -> usize {
        self.table_page()
            .map_or(usize::from(table_row(self.cursor)), |(start, _)| {
                ((self.cursor.value() - start.value()) / 16) as usize
            })
    }

    fn move_block(&mut self, movement: BrowseMove) -> CodePoint {
        let Some(selected) = self.block_selected_index() else {
            return self.cursor;
        };
        let last = self.block_count() - 1;
        let target = match movement {
            BrowseMove::Up => selected.saturating_sub(1),
            BrowseMove::Down => selected.saturating_add(1).min(last),
            BrowseMove::LargeBackward => selected.saturating_sub(16),
            BrowseMove::LargeForward => selected.saturating_add(16).min(last),
            BrowseMove::First => 0,
            BrowseMove::Last => last,
            _ => selected,
        };
        if target == selected {
            return self.cursor;
        }
        self.block_index = self
            .block_item(target)
            .expect("the target block exists")
            .index();
        self.block().start()
    }

    fn block_selected_index(&self) -> Option<usize> {
        match &self.block_filter {
            Some(filter) => filter
                .blocks
                .iter()
                .position(|block| block.index() == self.block_index),
            None => Some(self.block_index),
        }
    }
}

fn table_row(cursor: CodePoint) -> u8 {
    (cursor.value() & 0xff) as u8 / 16
}

fn move_plane(cursor: CodePoint, movement: BrowseMove) -> CodePoint {
    let plane = Plane::for_code_point(cursor);
    let target = match movement {
        BrowseMove::Up => plane.number().checked_sub(1),
        BrowseMove::Down => plane.number().checked_add(1),
        BrowseMove::First => Some(0),
        BrowseMove::Last => Some(Plane::LAST_NUMBER),
        _ => None,
    };

    target.and_then(Plane::new).map_or(cursor, |target| {
        valid_code_point(target.start().value() | (cursor.value() & 0xffff))
    })
}

fn move_range(cursor: CodePoint, movement: BrowseMove) -> CodePoint {
    let range = PlaneRange::for_code_point(cursor);
    let target = match movement {
        BrowseMove::Up => Some(range.index().saturating_sub(1)),
        BrowseMove::Down => Some(range.index().saturating_add(1)),
        BrowseMove::LargeBackward => Some(range.index().saturating_sub(16)),
        BrowseMove::LargeForward => Some(range.index().saturating_add(16)),
        BrowseMove::First => Some(0),
        BrowseMove::Last => Some(u8::MAX),
        _ => None,
    };

    let offset = range
        .offset_of(cursor)
        .expect("a code point belongs to its derived range");
    target.map_or(cursor, |index| {
        range.plane().range(index).code_point(offset)
    })
}

fn move_table(cursor: CodePoint, movement: BrowseMove) -> CodePoint {
    let plane = Plane::for_code_point(cursor);
    let range = PlaneRange::for_code_point(cursor);
    let value = cursor.value();
    let target = match movement {
        BrowseMove::Left if value > plane.start().value() => Some(value - 1),
        BrowseMove::Right if value < plane.end().value() => Some(value + 1),
        BrowseMove::Up if value - plane.start().value() >= 16 => Some(value - 16),
        BrowseMove::Down if plane.end().value() - value >= 16 => Some(value + 16),
        BrowseMove::LargeBackward => range.index().checked_sub(1).map(|index| {
            range
                .plane()
                .range(index)
                .code_point(range_offset(range, cursor))
                .value()
        }),
        BrowseMove::LargeForward => range.index().checked_add(1).map(|index| {
            range
                .plane()
                .range(index)
                .code_point(range_offset(range, cursor))
                .value()
        }),
        BrowseMove::First => Some(range.start().value()),
        BrowseMove::Last => Some(range.end().value()),
        _ => None,
    };

    target.map_or(cursor, valid_code_point)
}

fn move_block_table(cursor: CodePoint, movement: BrowseMove, block: UnicodeBlock) -> CodePoint {
    let start = block.start().value();
    let end = block.end().value();
    let value = cursor.value();
    let page = (value - start) / 256;
    let target = match movement {
        BrowseMove::Left if value > start => Some(value - 1),
        BrowseMove::Right if value < end => Some(value + 1),
        BrowseMove::Up if value - start >= 16 => Some(value - 16),
        BrowseMove::Down if end - value >= 16 => Some(value + 16),
        BrowseMove::LargeBackward if page > 0 => {
            Some(start + (page - 1) * 256 + (value - start) % 256)
        }
        BrowseMove::LargeForward if start + (page + 1) * 256 <= end => {
            Some((start + (page + 1) * 256 + (value - start) % 256).min(end))
        }
        BrowseMove::First => Some(start),
        BrowseMove::Last => Some(end),
        _ => None,
    };
    target.map_or(cursor, valid_code_point)
}

fn range_offset(range: PlaneRange, cursor: CodePoint) -> u8 {
    range
        .offset_of(cursor)
        .expect("a code point belongs to its derived range")
}

fn valid_code_point(value: u32) -> CodePoint {
    CodePoint::new(value).expect("browser-derived values are valid Unicode code points")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn advances_and_goes_back_through_the_browse_hierarchy() {
        let mut state = browse_state(0x0041);

        assert_eq!(state.level(), BrowseLevel::Plane);
        assert_eq!(state.advance(), BrowseTarget::Browser);
        assert_eq!(state.level(), BrowseLevel::Range);
        assert_eq!(state.advance(), BrowseTarget::Browser);
        assert_eq!(state.level(), BrowseLevel::CodePointTable);
        assert_eq!(state.advance(), BrowseTarget::Inspector);
        assert_eq!(state.level(), BrowseLevel::CodePointTable);
        assert_eq!(state.back(), BrowseTarget::Browser);
        assert_eq!(state.level(), BrowseLevel::Range);
        assert_eq!(state.back(), BrowseTarget::Browser);
        assert_eq!(state.level(), BrowseLevel::Plane);
        assert_eq!(state.back(), BrowseTarget::Inspector);
        assert_eq!(state.level(), BrowseLevel::Plane);

        let mut direct_range = browse_state_at(BrowseLevel::Range, 0x0041);
        assert_eq!(direct_range.back(), BrowseTarget::Inspector);
        let mut direct_table = browse_state_at(BrowseLevel::CodePointTable, 0x0041);
        assert_eq!(direct_table.back(), BrowseTarget::Inspector);
    }

    #[test]
    fn moves_between_planes_while_preserving_the_plane_offset() {
        let mut state = browse_state(0x2_abcd);

        assert!(state.move_cursor(BrowseMove::Up));
        assert_eq!(state.cursor().value(), 0x1_abcd);
        assert!(state.move_cursor(BrowseMove::First));
        assert_eq!(state.cursor().value(), 0xabcd);
        assert!(!state.move_cursor(BrowseMove::Up));
        assert!(state.move_cursor(BrowseMove::Last));
        assert_eq!(state.cursor().value(), 0x10_abcd);
        assert!(!state.move_cursor(BrowseMove::Down));
    }

    #[test]
    fn moves_between_ranges_while_preserving_the_range_offset() {
        let mut state = browse_state_at(BrowseLevel::Range, 0x1_23ab);

        assert!(state.move_cursor(BrowseMove::Up));
        assert_eq!(state.cursor().value(), 0x1_22ab);
        assert!(state.move_cursor(BrowseMove::LargeBackward));
        assert_eq!(state.cursor().value(), 0x1_12ab);
        assert!(state.move_cursor(BrowseMove::First));
        assert_eq!(state.cursor().value(), 0x1_00ab);
        assert!(!state.move_cursor(BrowseMove::Up));
        assert!(state.move_cursor(BrowseMove::Last));
        assert_eq!(state.cursor().value(), 0x1_ffab);
        assert!(!state.move_cursor(BrowseMove::LargeForward));

        let mut near_first = browse_state_at(BrowseLevel::Range, 0x1_05ab);
        assert!(near_first.move_cursor(BrowseMove::LargeBackward));
        assert_eq!(near_first.cursor().value(), 0x1_00ab);
        let mut near_last = browse_state_at(BrowseLevel::Range, 0x1_faab);
        assert!(near_last.move_cursor(BrowseMove::LargeForward));
        assert_eq!(near_last.cursor().value(), 0x1_ffab);
    }

    #[test]
    fn table_directional_movement_crosses_ranges_but_not_planes() {
        let mut state = browse_state_at(BrowseLevel::CodePointTable, 0x00ff);

        assert!(state.move_cursor(BrowseMove::Right));
        assert_eq!(state.cursor().value(), 0x0100);
        assert!(state.move_cursor(BrowseMove::Up));
        assert_eq!(state.cursor().value(), 0x00f0);

        let mut first = browse_state_at(BrowseLevel::CodePointTable, 0x0000);
        assert!(!first.move_cursor(BrowseMove::Left));
        assert!(!first.move_cursor(BrowseMove::Up));

        let mut last = browse_state_at(BrowseLevel::CodePointTable, 0x10_ffff);
        assert!(!last.move_cursor(BrowseMove::Right));
        assert!(!last.move_cursor(BrowseMove::Down));
    }

    #[test]
    fn table_large_movement_preserves_offset_and_stops_at_plane_boundaries() {
        let mut state = browse_state_at(BrowseLevel::CodePointTable, 0x1_23ab);

        assert!(state.move_cursor(BrowseMove::LargeBackward));
        assert_eq!(state.cursor().value(), 0x1_22ab);
        assert!(state.move_cursor(BrowseMove::LargeForward));
        assert_eq!(state.cursor().value(), 0x1_23ab);
        assert!(state.move_cursor(BrowseMove::First));
        assert_eq!(state.cursor().value(), 0x1_2300);
        assert!(state.move_cursor(BrowseMove::Last));
        assert_eq!(state.cursor().value(), 0x1_23ff);

        let mut first = browse_state_at(BrowseLevel::CodePointTable, 0x1_00ab);
        assert!(!first.move_cursor(BrowseMove::LargeBackward));
        let mut last = browse_state_at(BrowseLevel::CodePointTable, 0x1_ffab);
        assert!(!last.move_cursor(BrowseMove::LargeForward));
    }

    #[test]
    fn list_viewports_scroll_at_edges_and_are_retained_per_level() {
        let mut state = browse_state(0x0041);
        state.resize_list_viewports(10);

        for _ in 0..10 {
            state.move_cursor(BrowseMove::Down);
        }
        assert_eq!(state.visible_list_items(), Some(1..11));
        state.move_cursor(BrowseMove::Up);
        assert_eq!(state.visible_list_items(), Some(1..11));

        state.advance();
        assert_eq!(state.visible_list_items(), Some(0..10));

        for _ in 0..10 {
            state.move_cursor(BrowseMove::Down);
        }
        assert_eq!(state.visible_list_items(), Some(1..11));

        state.move_cursor(BrowseMove::Up);
        assert_eq!(state.visible_list_items(), Some(1..11));
        state.back();
        assert_eq!(state.visible_list_items(), Some(1..11));
        state.advance();
        assert_eq!(state.visible_list_items(), Some(1..11));
    }

    #[test]
    fn table_viewport_keeps_the_column_header_and_scrolls_only_at_row_edges() {
        let mut state = browse_state_at(BrowseLevel::CodePointTable, 0x0041);
        state.resize_list_viewports(10);

        assert_eq!(state.visible_table_rows(), Some(0..9));
        for _ in 0..5 {
            state.move_cursor(BrowseMove::Down);
        }
        assert_eq!(state.cursor().value(), 0x0091);
        assert_eq!(state.visible_table_rows(), Some(1..10));

        state.move_cursor(BrowseMove::Up);
        assert_eq!(state.cursor().value(), 0x0081);
        assert_eq!(state.visible_table_rows(), Some(1..10));

        state.move_cursor(BrowseMove::Last);
        assert_eq!(state.visible_table_rows(), Some(7..16));
        state.move_cursor(BrowseMove::Right);
        assert_eq!(state.cursor().value(), 0x0100);
        assert_eq!(state.visible_table_rows(), Some(0..9));
    }

    #[test]
    fn only_the_block_list_selects_the_next_named_block_from_a_gap() {
        assert!(BrowseState::in_block(valid_code_point(0x2fe0)).is_none());
        let mut state = browse_state_at(BrowseLevel::Block, 0x2fe0);
        state.resize_list_viewports(10);

        assert_eq!(
            state.selected_block().unwrap().name(),
            "Ideographic Description Characters"
        );
        assert_eq!(state.cursor().value(), 0x2ff0);
        assert!(state.move_cursor(BrowseMove::Up));
        assert_eq!(state.selected_block().unwrap().name(), "Kangxi Radicals");
        assert_eq!(state.cursor().value(), 0x2f00);
        let index = state.selected_block().unwrap().index();
        assert!(state.move_cursor(BrowseMove::LargeBackward));
        assert_eq!(state.selected_block().unwrap().index(), index - 16);
        assert!(state.move_cursor(BrowseMove::LargeForward));
        assert_eq!(state.selected_block().unwrap().index(), index);
        assert!(state.move_cursor(BrowseMove::Last));
        assert_eq!(
            state.selected_block().unwrap().end().value(),
            CodePoint::MAX_VALUE
        );
        assert!(!state.move_cursor(BrowseMove::Down));
        assert_eq!(
            state.visible_list_items().unwrap().end,
            UnicodeDatabase::blocks().len()
        );
        assert!(state.move_cursor(BrowseMove::First));
        assert_eq!(state.selected_block().unwrap().name(), "Basic Latin");
    }

    #[test]
    fn block_filter_matches_names_case_insensitively_in_code_point_order() {
        let mut state = browse_state_at(BrowseLevel::Block, 0x2192);
        state.open_block_filter();
        edit_filter(&mut state, "  LaTiN  ");

        let blocks = (0..state.block_count())
            .map(|index| state.block_item(index).unwrap())
            .collect::<Vec<_>>();
        assert!(!blocks.is_empty());
        assert!(
            blocks
                .iter()
                .all(|block| block.name().to_ascii_lowercase().contains("latin"))
        );
        assert!(
            blocks
                .windows(2)
                .all(|pair| pair[0].start() < pair[1].start())
        );
        assert_eq!(state.selected_block().unwrap().name(), "Basic Latin");
        assert_eq!(state.cursor().value(), 0);

        edit_filter(&mut state, "U+0000");
        assert_eq!(state.block_count(), 0);
        edit_filter(&mut state, "000000");
        assert_eq!(state.block_count(), 0);
        edit_filter(&mut state, "  ");
        assert_eq!(state.block_count(), UnicodeDatabase::blocks().len());
    }

    #[test]
    fn block_filter_keeps_matching_selection_and_retains_it_when_reediting_is_cleared() {
        let mut state = browse_state_at(BrowseLevel::Block, 0x2192);
        state.resize_list_viewports(5);
        state.open_block_filter();
        state.resize_list_viewports(5);
        edit_filter(&mut state, "arrow");
        assert_eq!(state.cursor().value(), 0x2192);
        let selected = state.selected_block();
        for movement in [
            BrowseMove::Up,
            BrowseMove::Down,
            BrowseMove::Left,
            BrowseMove::Right,
            BrowseMove::LargeBackward,
            BrowseMove::LargeForward,
            BrowseMove::First,
            BrowseMove::Last,
        ] {
            assert!(!state.move_cursor(movement));
            assert_eq!(state.selected_block(), selected);
        }
        assert_eq!(state.advance(), BrowseTarget::Browser);
        assert_eq!(state.level(), BrowseLevel::Block);
        state.apply_block_filter();
        state.move_cursor(BrowseMove::Down);
        let selected = state.selected_block();
        let cursor = state.cursor();
        state.open_block_filter();
        edit_filter(&mut state, "arrows");
        assert_eq!(state.selected_block(), selected);
        edit_filter(&mut state, "latin");
        assert_ne!(state.selected_block(), selected);
        state.open_block_filter();

        state.close_block_filter();
        assert!(state.block_filter().is_none());
        assert_eq!(state.cursor(), cursor);
        assert_eq!(state.selected_block(), selected);
        assert!(
            state
                .visible_list_items()
                .unwrap()
                .contains(&selected.unwrap().index())
        );
        assert_eq!(state.block_count(), UnicodeDatabase::blocks().len());
    }

    #[rstest]
    #[case(None, false, false)]
    #[case(Some("arrows"), false, false)]
    #[case(Some("not a block"), false, false)]
    #[case(Some("not a block"), true, false)]
    #[case(Some("not a block"), true, true)]
    #[case(Some(""), true, false)]
    #[case(Some(" \t "), true, false)]
    fn clearing_a_filter_retains_the_last_list_selection(
        #[case] query: Option<&str>,
        #[case] apply: bool,
        #[case] reedit: bool,
    ) {
        let mut state = browse_state_at(BrowseLevel::Block, 0x2192);
        state.open_block_filter();
        edit_filter(&mut state, "latin");
        state.apply_block_filter();
        state.move_cursor(BrowseMove::Last);
        let selected = state.selected_block();
        let cursor = state.cursor();
        assert_ne!(cursor.value(), 0x2192);

        if let Some(query) = query {
            state.open_block_filter();
            edit_filter(&mut state, query);
            if apply {
                state.apply_block_filter();
            }
            if reedit {
                assert_eq!(state.selected_block(), None);
                state.open_block_filter();
                edit_filter(&mut state, "arrows");
            }
        }
        state.close_block_filter();
        assert!(state.block_filter().is_none());
        assert_eq!(state.selected_block(), selected);
        assert_eq!(state.cursor(), cursor);
    }

    #[rstest]
    #[case(0x41, BrowseMove::Down)]
    #[case(0x41, BrowseMove::Last)]
    #[case(0x2192, BrowseMove::First)]
    fn clearing_a_filter_scrolls_only_enough_to_reveal_the_retained_selection(
        #[case] origin: u32,
        #[case] movement: BrowseMove,
    ) {
        let mut state = browse_state_at(BrowseLevel::Block, origin);
        state.resize_list_viewports(5);
        let original_viewport = state.visible_list_items().unwrap();
        state.open_block_filter();
        edit_filter(&mut state, "latin");
        state.apply_block_filter();
        state.move_cursor(movement);
        let selected = state.selected_block().unwrap();
        state.resize_list_viewports(5);
        state.close_block_filter();
        let visible = state.visible_list_items().unwrap();
        assert_eq!(state.selected_block(), Some(selected));
        assert_eq!(visible.len(), original_viewport.len());
        if original_viewport.contains(&selected.index()) {
            assert_eq!(visible, original_viewport);
        } else if selected.index() < original_viewport.start {
            assert_eq!(visible.start, selected.index());
        } else {
            assert_eq!(visible.end, selected.index() + 1);
        }
    }

    #[test]
    fn block_filter_with_no_matches_cannot_move_or_open_a_block_and_can_be_edited() {
        let mut state = browse_state_at(BrowseLevel::Block, 0x2192);
        state.open_block_filter();
        edit_filter(&mut state, "not a block");
        state.apply_block_filter();
        assert!(!state.is_editing_block_filter());
        state.resize_list_viewports(10);
        assert_eq!(state.selected_block(), None);
        assert_eq!(state.visible_list_items(), Some(0..0));
        for movement in [
            BrowseMove::Up,
            BrowseMove::Down,
            BrowseMove::First,
            BrowseMove::Last,
        ] {
            assert!(!state.move_cursor(movement));
        }
        assert_eq!(state.advance(), BrowseTarget::Browser);
        assert_eq!(state.level(), BrowseLevel::Block);

        state.open_block_filter();
        edit_filter(&mut state, "latin");
        state.apply_block_filter();
        assert_eq!(state.selected_block().unwrap().name(), "Basic Latin");
        state.move_cursor(BrowseMove::Down);
        assert_eq!(state.selected_block().unwrap().name(), "Latin-1 Supplement");
    }

    #[test]
    fn block_filter_scrolls_within_matches_and_survives_the_code_point_table() {
        let mut state = browse_state_at(BrowseLevel::Block, 0x41);
        state.open_block_filter();
        edit_filter(&mut state, "latin");
        state.apply_block_filter();
        state.resize_list_viewports(5);
        for _ in 0..5 {
            state.move_cursor(BrowseMove::Down);
        }
        assert_eq!(state.visible_list_items(), Some(1..6));
        let selected = state.selected_block();
        state.advance();
        state.move_cursor(BrowseMove::Right);
        state.resize_list_viewports(4);
        assert!(state.is_block_table());
        state.close_block_filter();
        assert!(state.block_filter().is_some());
        assert_eq!(state.back(), BrowseTarget::Browser);
        assert_eq!(state.selected_block(), selected);
        assert_eq!(state.block_filter().unwrap().value(), "latin");
        assert_eq!(state.visible_list_items(), Some(2..6));
        assert!(!state.is_editing_block_filter());
        state.open_block_filter();
        state.resize_list_viewports(4);
        assert_eq!(state.visible_list_items(), Some(4..6));
        state.apply_block_filter();
        state.resize_list_viewports(4);
        assert_eq!(state.visible_list_items(), Some(4..8));
        state.move_cursor(BrowseMove::Last);
        assert_eq!(state.visible_list_items().unwrap().end, state.block_count());
        assert!(!state.move_cursor(BrowseMove::Down));
        state.move_cursor(BrowseMove::First);
        assert_eq!(state.visible_list_items(), Some(0..4));
    }

    #[rstest]
    #[case(false)]
    #[case(true)]
    fn clearing_an_edited_filter_after_resize_keeps_the_previous_selection_visible(
        #[case] reedit: bool,
    ) {
        let mut state = browse_state_at(BrowseLevel::Block, 0x2192);
        let mut cursor = state.cursor();
        state.resize_list_viewports(20);
        state.open_block_filter();
        edit_filter(&mut state, "latin");
        if reedit {
            state.apply_block_filter();
            state.move_cursor(BrowseMove::Last);
            cursor = state.cursor();
            state.open_block_filter();
            edit_filter(&mut state, "arrows");
        }
        state.resize_list_viewports(3);
        state.close_block_filter();
        let visible = state.visible_list_items().unwrap();
        assert_eq!(visible.len(), 3);
        assert!(visible.contains(&state.selected_block().unwrap().index()));
        assert_eq!(state.cursor(), cursor);
    }

    #[test]
    fn block_filter_only_opens_at_the_block_level_and_reedits_the_existing_query() {
        for level in [
            BrowseLevel::Plane,
            BrowseLevel::Range,
            BrowseLevel::CodePointTable,
        ] {
            let mut state = browse_state_at(level, 0x41);
            state.open_block_filter();
            assert!(state.block_filter().is_none());
        }
        let mut state = browse_state_at(BrowseLevel::Block, 0x41);
        state.open_block_filter();
        edit_filter(&mut state, "latin");
        state.apply_block_filter();
        assert!(!state.is_editing_block_filter());
        state.edit_block_filter(InputRequest::DeleteLine);
        assert_eq!(state.block_filter().unwrap().value(), "latin");
        state.open_block_filter();
        assert!(state.is_editing_block_filter());
        assert_eq!(state.block_filter().unwrap().value(), "latin");
        state.close_block_filter();
        state.open_block_filter();
        assert_eq!(state.block_filter().unwrap().value(), "");
        state.apply_block_filter();
        assert!(state.block_filter().is_none());
    }

    fn edit_filter(state: &mut BrowseState, query: &str) {
        state.edit_block_filter(InputRequest::DeleteLine);
        for character in query.chars() {
            state.edit_block_filter(InputRequest::InsertChar(character));
        }
    }

    #[rstest::rstest]
    #[case(false)]
    #[case(true)]
    fn block_table_limits_movement_to_a_short_block_and_returns_to_its_list(#[case] direct: bool) {
        let mut state = if direct {
            BrowseState::in_block(valid_code_point(0x2ff5)).unwrap()
        } else {
            let mut state = browse_state_at(BrowseLevel::Block, 0x2ff5);
            assert_eq!(state.advance(), BrowseTarget::Browser);
            state
        };
        state.resize_list_viewports(10);
        assert!(state.is_block_table());
        assert_eq!(state.table_page().unwrap().0.value(), 0x2ff0);
        assert_eq!(state.visible_table_rows(), Some(0..1));
        assert!(!state.move_cursor(BrowseMove::LargeForward));
        assert!(!state.move_cursor(BrowseMove::Up));
        assert!(state.move_cursor(BrowseMove::Last));
        assert_eq!(state.cursor().value(), 0x2fff);
        assert!(!state.move_cursor(BrowseMove::Right));
        assert!(!state.move_cursor(BrowseMove::Down));
        assert_eq!(state.back(), BrowseTarget::Browser);
        assert_eq!(state.level(), BrowseLevel::Block);
        assert_eq!(
            state.selected_block().unwrap().name(),
            "Ideographic Description Characters"
        );
        assert_eq!(state.back(), BrowseTarget::Inspector);
    }

    #[test]
    fn block_table_pages_through_a_long_block_and_clips_the_final_page() {
        let mut state = browse_state_at(BrowseLevel::Block, 0x2_00ab);
        state.resize_list_viewports(10);
        assert_eq!(
            state.selected_block().unwrap().name(),
            "CJK Unified Ideographs Extension B"
        );
        state.advance();
        assert_eq!(state.table_page().unwrap().0.value(), 0x2_0000);
        assert_eq!(state.table_page().unwrap().1.value(), 0x2_00ff);
        assert!(state.move_cursor(BrowseMove::LargeForward));
        assert_eq!(state.cursor().value(), 0x2_01ab);
        assert!(state.move_cursor(BrowseMove::Last));
        assert_eq!(state.cursor().value(), 0x2_a6df);
        assert_eq!(state.table_page().unwrap().0.value(), 0x2_a600);
        assert_eq!(state.visible_table_rows().unwrap().end, 14);
        assert!(!state.move_cursor(BrowseMove::LargeForward));
        assert!(!state.move_cursor(BrowseMove::Right));
        assert!(state.move_cursor(BrowseMove::LargeBackward));
        assert_eq!(state.cursor().value(), 0x2_a5df);
    }

    #[test]
    fn block_table_pages_are_relative_to_the_block_start() {
        let mut state = browse_state_at(BrowseLevel::Block, 0xfb60);
        assert_eq!(
            state.selected_block().unwrap().name(),
            "Arabic Presentation Forms-A"
        );
        state.advance();
        assert_eq!(state.table_page().unwrap().0.value(), 0xfb50);
        assert_eq!(state.table_page().unwrap().1.value(), 0xfc4f);
        assert!(state.move_cursor(BrowseMove::LargeForward));
        assert_eq!(state.cursor().value(), 0xfc60);
        assert_eq!(state.table_page().unwrap().0.value(), 0xfc50);
        assert!(state.move_cursor(BrowseMove::Last));
        assert_eq!(state.table_page().unwrap().0.value(), 0xfd50);
        assert_eq!(state.table_page().unwrap().1.value(), 0xfdff);
    }

    fn browse_state(value: u32) -> BrowseState {
        BrowseState::at(BrowseLevel::Plane, CodePoint::new(value).unwrap())
    }

    fn browse_state_at(level: BrowseLevel, value: u32) -> BrowseState {
        BrowseState::at(level, CodePoint::new(value).unwrap())
    }
}
