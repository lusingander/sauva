use ratatui::{
    Frame,
    layout::{Margin, Rect},
    style::Style,
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};

use crate::{
    app::AppState,
    ui::{
        layout,
        scrollbar::{self, ViewportScrollbar},
        selectable_list_line,
        theme::ColorTheme,
    },
    unicode::UnicodeDatabase,
};

struct DialogLayout {
    background: Rect,
    border: Rect,
    list: Rect,
}

fn dialog_layout(area: Rect, count: usize) -> DialogLayout {
    let width = area.width.saturating_sub(2).min(76);
    let height = area.height.min(count.min(6) as u16 + 4);
    let background = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let border = background.inner(Margin::new(1, 1));
    let list = border.inner(Margin::new(2, 1));
    DialogLayout {
        background,
        border,
        list,
    }
}

pub fn viewport_height(area: Rect, count: usize) -> usize {
    layout::calculate(area).map_or(0, |shell| {
        usize::from(dialog_layout(shell.main, count).list.height)
    })
}

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, theme: &ColorTheme) {
    let dialog = state.mapping_dialog().expect("the mapping dialog is open");
    let count = dialog.code_points().len();
    let layout = dialog_layout(area, count);
    let muted = Style::new().fg(theme.muted);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border_style())
        .style(theme.base_style())
        .title(Line::styled(
            format!(" {} ", dialog.label()),
            theme.heading_style(),
        ))
        .title(Line::styled(format!(" {} ", state.selected()), muted).right_aligned());
    frame.render_widget(Clear, layout.background);
    frame.render_widget(
        Block::default().style(theme.base_style()),
        layout.background,
    );
    frame.render_widget(block, layout.border);

    let visible = dialog.visible_range();
    let position_width = count.to_string().len();
    let rows = visible.clone().map(|index| {
        let point = dialog.code_points()[index];
        let representation = UnicodeDatabase::display_representation(point);
        let name = UnicodeDatabase::primary_name_or_fallback(point);
        selectable_list_line(
            Line::from(format!(
                "{:>position_width$}  {point:<8}  {representation} — {name}",
                index + 1,
                point = point.to_string(),
            )),
            index == dialog.selected_index(),
            layout.list.width,
            theme.selection,
        )
    });
    frame.render_widget(Paragraph::new(rows.collect::<Vec<_>>()), layout.list);
    frame.render_widget(
        ViewportScrollbar::new(count, visible).style(theme.border_style()),
        scrollbar::area_after(layout.list),
    );
}
