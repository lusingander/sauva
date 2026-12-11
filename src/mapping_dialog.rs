use std::ops::Range;

use crate::{unicode::CodePoint, viewport::ListViewport};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingMove {
    Previous,
    Next,
    First,
    Last,
}

#[derive(Debug, Clone)]
pub struct MappingDialogState {
    label: &'static str,
    code_points: Vec<CodePoint>,
    selected_index: usize,
    viewport: ListViewport,
}

impl MappingDialogState {
    pub fn new(label: &'static str, code_points: Vec<CodePoint>) -> Self {
        assert!(
            code_points.len() > 1,
            "single mappings are followed directly"
        );
        Self {
            label,
            code_points,
            selected_index: 0,
            viewport: ListViewport::default(),
        }
    }

    pub const fn label(&self) -> &'static str {
        self.label
    }

    pub fn code_points(&self) -> &[CodePoint] {
        &self.code_points
    }

    pub const fn selected_index(&self) -> usize {
        self.selected_index
    }

    pub fn selected(&self) -> CodePoint {
        self.code_points[self.selected_index]
    }

    pub fn visible_range(&self) -> Range<usize> {
        self.viewport.visible_range(self.code_points.len())
    }

    pub fn resize_viewport(&mut self, height: usize) {
        self.viewport
            .resize(height, self.selected_index, self.code_points.len());
    }

    pub fn move_selection(&mut self, movement: MappingMove) {
        let last = self.code_points.len() - 1;
        self.selected_index = match movement {
            MappingMove::Previous => self.selected_index.saturating_sub(1),
            MappingMove::Next => (self.selected_index + 1).min(last),
            MappingMove::First => 0,
            MappingMove::Last => last,
        };
        self.viewport
            .ensure_visible(self.selected_index, self.code_points.len());
    }
}
