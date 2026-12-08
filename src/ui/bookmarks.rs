use jiff::tz::TimeZone;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::AppState,
    ui::{
        applied_filter_label,
        key_value::{self, KeyValue},
        layout, matched_spans,
        scrollbar::{self, ViewportScrollbar},
        selectable_list_line, selection_preview,
        settings::{UiSettings, format_bookmark_date},
        text_input,
        theme::ColorTheme,
        workspace,
    },
    unicode::{CodePoint, UnicodeDatabase},
};

pub fn render(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    color_theme: &ColorTheme,
    ui: &UiSettings,
) {
    let bookmarks = state.bookmarks();
    let editing = bookmarks.is_editing_filter();
    let layout = layout::bookmarks(area, editing);
    if let Some(input) = layout.input {
        text_input::render(
            frame,
            input,
            bookmarks.filter().unwrap(),
            "Filter  ",
            &ui.input_cursor,
            color_theme,
        );
    }
    let query = bookmarks.filter().map(|input| input.value().trim_ascii());
    let count = bookmarks.entries().len();
    let count_label = if query.is_some() {
        format!("{} / {count} bookmarks", bookmarks.item_count())
    } else {
        format!(
            "{count} {}",
            if count == 1 { "bookmark" } else { "bookmarks" }
        )
    };
    let summary = format!("{count_label} · {}", bookmarks.sort().label());
    let summary = if !editing && let Some(query) = query {
        let suffix = format!(" · {summary}");
        let heading = workspace::primary_section(layout.list).heading;
        let query_width = usize::from(heading.width).saturating_sub(
            Line::from("Bookmarks  ").width() + Line::from(suffix.as_str()).width(),
        );
        format!("{}{suffix}", applied_filter_label(query, query_width))
    } else {
        summary
    };
    let content = workspace::render_primary_heading(
        frame,
        layout.list,
        "Bookmarks",
        Some(&summary),
        color_theme,
    );
    let visible = bookmarks.visible_range();
    let lines = if bookmarks.entries().is_empty() {
        vec![
            Line::from("No bookmarks yet"),
            Line::styled(
                "Save code points from the Inspector",
                Style::new().fg(color_theme.muted),
            ),
        ]
    } else if bookmarks.item_count() == 0 {
        vec![Line::styled(
            "No matching bookmarks",
            Style::new().fg(color_theme.muted),
        )]
    } else {
        visible
            .clone()
            .map(|index| {
                let selected = !editing && index == bookmarks.selected_index();
                selectable_list_line(
                    bookmark_line(
                        bookmarks.item(index).unwrap().code_point(),
                        query,
                        color_theme.match_style(selected),
                    ),
                    selected,
                    content.width,
                    color_theme.selection,
                )
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(lines), content);
    frame.render_widget(
        ViewportScrollbar::new(bookmarks.item_count(), visible).style(color_theme.border_style()),
        scrollbar::area_for_primary(frame.area(), layout.list, content),
    );
    let selected = bookmarks.selected().filter(|_| !editing);
    if let Some(preview) = layout.preview {
        if let Some(bookmark) = selected {
            selection_preview::render_bookmark(
                frame,
                preview,
                bookmark,
                state.glyph_preview(),
                ui,
                color_theme,
            );
        } else {
            let content =
                workspace::render_rail_heading(frame, preview, "Selection", None, color_theme);
            frame.render_widget(
                Paragraph::new("No bookmark selected").style(Style::new().fg(color_theme.muted)),
                content,
            );
        }
    }
    if let Some(summary) = layout.summary {
        workspace::render_divider(
            frame,
            Rect::new(summary.x + 1, summary.y, summary.width.saturating_sub(3), 1),
            color_theme,
        );
        if let Some(bookmark) = selected {
            let formatted = format_bookmark_date(
                bookmark.added_at(),
                &ui.bookmark_date_format,
                TimeZone::system(),
            )
            .unwrap_or_else(|_| bookmark.added_at().to_string());
            let entries = [
                KeyValue::new("Added at", &formatted),
                KeyValue::new(
                    "Name",
                    UnicodeDatabase::primary_name_or_fallback(bookmark.code_point()),
                ),
            ];
            let area = workspace::primary_canvas(Rect::new(
                summary.x,
                summary.y + 1,
                summary.width,
                summary.height.saturating_sub(1),
            ));
            key_value::render_entries(frame, area, 10, &entries, color_theme);
        }
    }
}

fn bookmark_line(code_point: CodePoint, query: Option<&str>, match_style: Style) -> Line<'static> {
    let representation = UnicodeDatabase::display_representation(code_point);
    let text = representation.as_str();
    let width = Line::from(text).width();
    let mut spans = if matches!(width, 1 | 2) {
        vec![Span::raw(text.to_owned()), Span::raw(" ".repeat(4 - width))]
    } else {
        vec![Span::raw("·   ")]
    };
    let notation = code_point.to_string();
    spans.extend(matched_spans(&notation, query, match_style));
    spans.push(Span::raw(
        " ".repeat(8usize.saturating_sub(notation.len()) + 2),
    ));
    if !matches!(width, 1 | 2) {
        spans.push(Span::raw(format!("{text} — ")));
    }
    spans.extend(matched_spans(
        UnicodeDatabase::primary_name_or_fallback(code_point),
        query,
        match_style,
    ));
    Line::from(spans)
}
