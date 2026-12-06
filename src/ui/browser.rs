use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    app::AppState,
    browser::{BrowseLevel, BrowseState},
    ui::{
        key_value::{self, KeyValue},
        layout::{self, browser},
        matched_spans,
        scrollbar::{self, ViewportScrollbar},
        selectable_list_line, selection_preview,
        settings::UiSettings,
        text_input,
        theme::ColorTheme,
        workspace,
    },
    unicode::{CodePoint, Plane, UnicodeDatabase, plane::PlaneRange},
};

pub fn render(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    color_theme: &ColorTheme,
    ui: &UiSettings,
) {
    let browse = state
        .browse()
        .expect("the browser view always has browse state");
    let layout = browser(area, browse.level());

    match browse.level() {
        BrowseLevel::Plane => {
            if let Some(context) = layout.context {
                render_plane_context(frame, context, browse.cursor(), color_theme);
            }
            render_plane_navigator(
                frame,
                layout.navigator,
                browse.cursor(),
                browse
                    .visible_list_items()
                    .expect("the plane level has a list viewport"),
                color_theme,
            );
        }
        BrowseLevel::Range => {
            if let Some(context) = layout.context {
                render_range_context(frame, context, browse.cursor(), color_theme);
            }
            render_range_navigator(
                frame,
                layout.navigator,
                browse.cursor(),
                browse
                    .visible_list_items()
                    .expect("the range level has a list viewport"),
                color_theme,
            );
        }
        BrowseLevel::Block => {
            if let Some(context) = layout.context {
                render_block_context(frame, context, browse, color_theme);
            }
            let navigator = match browse
                .block_filter()
                .filter(|_| browse.is_editing_block_filter())
            {
                Some(input) => {
                    let filtered = layout::search(area);
                    text_input::render(
                        frame,
                        filtered.input,
                        input,
                        "Filter  ",
                        &ui.input_cursor,
                        color_theme,
                    );
                    filtered.results
                }
                None => layout.navigator,
            };
            render_block_navigator(
                frame,
                navigator,
                browse,
                browse
                    .visible_list_items()
                    .expect("the block level has a list viewport"),
                color_theme,
            );
        }
        BrowseLevel::CodePointTable => {
            if let Some(context) = layout.context {
                selection_preview::render(
                    frame,
                    context,
                    browse.cursor(),
                    None,
                    state.glyph_preview(),
                    color_theme,
                );
            }
            render_code_point_table(
                frame,
                layout.navigator,
                browse,
                browse
                    .visible_table_rows()
                    .expect("the code point table level has a row viewport"),
                color_theme,
            );
        }
    }
}

fn render_block_navigator(
    frame: &mut Frame,
    area: Rect,
    browse: &BrowseState,
    visible_items: std::ops::Range<usize>,
    color_theme: &ColorTheme,
) {
    let selected = browse.selected_block();
    let query = browse.block_filter().map(|input| {
        input
            .value()
            .trim_matches(|character: char| character.is_ascii_whitespace())
    });
    let count = browse.block_filter().map(|_| {
        format!(
            "{} / {}",
            browse.block_count(),
            UnicodeDatabase::blocks().len()
        )
    });
    let content =
        workspace::render_primary_heading(frame, area, "Blocks", count.as_deref(), color_theme);
    if !browse.is_editing_block_filter()
        && let (Some(query), Some(count)) = (query, count.as_deref())
    {
        let heading = workspace::primary_section(area).heading;
        let query_start = Line::from("Blocks  ").width() as u16;
        let count_width = Line::from(count).width() as u16;
        let query_area = Rect::new(
            heading.x + query_start,
            heading.y,
            heading.width.saturating_sub(query_start + count_width + 2),
            heading.height,
        );
        frame.render_widget(
            Paragraph::new(applied_filter_label(query, usize::from(query_area.width)))
                .style(Style::new().fg(color_theme.muted)),
            query_area,
        );
    }
    let rows = if browse.block_count() == 0 {
        vec![Line::styled(
            "No matching blocks",
            Style::new().fg(color_theme.muted),
        )]
    } else {
        visible_items
            .clone()
            .map(|index| {
                let item = browse
                    .block_item(index)
                    .expect("the viewport contains valid blocks");
                let is_selected = !browse.is_editing_block_filter() && Some(item) == selected;
                let mut spans = vec![Span::raw(format!(
                    "{:06X}–{:06X}  ",
                    item.start().value(),
                    item.end().value(),
                ))];
                spans.extend(matched_spans(
                    item.name(),
                    query,
                    color_theme.match_style(is_selected),
                ));
                selectable_list_line(
                    Line::from(spans),
                    is_selected,
                    content.width,
                    color_theme.selection,
                )
            })
            .collect::<Vec<_>>()
    };

    frame.render_widget(Paragraph::new(rows), content);
    frame.render_widget(
        ViewportScrollbar::new(browse.block_count(), visible_items)
            .style(color_theme.border_style()),
        scrollbar::area_for_primary(frame.area(), area, content),
    );
}

fn applied_filter_label(query: &str, width: usize) -> String {
    let text = format!("Filter: {query}");
    if Line::from(text.as_str()).width() <= width {
        return text;
    }
    let mut label = String::new();
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        let grapheme_width = Span::raw(grapheme).width();
        if used + grapheme_width >= width {
            break;
        }
        label.push_str(grapheme);
        used += grapheme_width;
    }
    if width > 0 {
        label.push('…');
    }
    label
}

fn render_block_context(
    frame: &mut Frame,
    area: Rect,
    browse: &BrowseState,
    color_theme: &ColorTheme,
) {
    let Some(block) = browse
        .selected_block()
        .filter(|_| !browse.is_editing_block_filter())
    else {
        let content = workspace::render_rail_heading(frame, area, "Selection", None, color_theme);
        frame.render_widget(
            Paragraph::new("No block selected").style(Style::new().fg(color_theme.muted)),
            content,
        );
        return;
    };
    let start = block.start().to_string();
    let end = block.end().to_string();
    let size = (block.end().value() - block.start().value() + 1).to_string();
    let plane = block.start().plane().to_string();
    let entries = [
        KeyValue::new("Name", block.name()),
        KeyValue::new("Plane", &plane),
        KeyValue::new("Start", &start),
        KeyValue::new("End", &end),
        KeyValue::new("Size", &size),
    ];

    key_value::render(frame, area, "Selection", 7, &entries, color_theme);
}

fn render_plane_navigator(
    frame: &mut Frame,
    area: Rect,
    cursor: CodePoint,
    visible_items: std::ops::Range<usize>,
    color_theme: &ColorTheme,
) {
    let selected = Plane::for_code_point(cursor);
    let content = workspace::render_primary_heading(frame, area, "Planes", None, color_theme);
    let rows = visible_items
        .clone()
        .map(|number| {
            let plane = Plane::new(number as u8).expect("the viewport contains valid planes");
            let is_selected = plane == selected;
            selectable_list_line(
                Line::from(format!(
                    "Plane {:>2}  {}",
                    plane.number(),
                    plane.name().unwrap_or("Reserved")
                )),
                is_selected,
                content.width,
                color_theme.selection,
            )
        })
        .collect::<Vec<_>>();

    frame.render_widget(Paragraph::new(rows), content);
    frame.render_widget(
        ViewportScrollbar::new(Plane::COUNT, visible_items).style(color_theme.border_style()),
        scrollbar::area_for_primary(frame.area(), area, content),
    );
}

fn render_plane_context(
    frame: &mut Frame,
    area: Rect,
    cursor: CodePoint,
    color_theme: &ColorTheme,
) {
    let plane = Plane::for_code_point(cursor);
    let number = plane.number().to_string();
    let start = plane.start().to_string();
    let end = plane.end().to_string();
    let entries = [
        KeyValue::new("Plane", &number),
        KeyValue::new("Name", plane.name().unwrap_or("Reserved")),
        KeyValue::new("Start", &start),
        KeyValue::new("End", &end),
    ];

    key_value::render(frame, area, "Selection", 7, &entries, color_theme);
}

fn render_range_navigator(
    frame: &mut Frame,
    area: Rect,
    cursor: CodePoint,
    visible_items: std::ops::Range<usize>,
    color_theme: &ColorTheme,
) {
    let selected = PlaneRange::for_code_point(cursor);
    let plane = format!("Plane {}", selected.plane().number());
    let content =
        workspace::render_primary_heading(frame, area, "Ranges", Some(&plane), color_theme);
    let rows = visible_items
        .clone()
        .map(|index| {
            let range = selected.plane().range(index as u8);
            let is_selected = range == selected;
            selectable_list_line(
                Line::from(format!("{}–{}", range.start(), range.end())),
                is_selected,
                content.width,
                color_theme.selection,
            )
        })
        .collect::<Vec<_>>();

    frame.render_widget(Paragraph::new(rows), content);
    frame.render_widget(
        ViewportScrollbar::new(PlaneRange::COUNT_PER_PLANE, visible_items)
            .style(color_theme.border_style()),
        scrollbar::area_for_primary(frame.area(), area, content),
    );
}

fn render_range_context(
    frame: &mut Frame,
    area: Rect,
    cursor: CodePoint,
    color_theme: &ColorTheme,
) {
    let range = PlaneRange::for_code_point(cursor);
    let plane = range.plane();
    let plane_number = plane.number().to_string();
    let range_number = format!("{} of 255", range.index());
    let start = range.start().to_string();
    let end = range.end().to_string();
    let blocks = {
        let names =
            UnicodeDatabase::block_names_in_range(range.start(), range.end()).collect::<Vec<_>>();
        if names.is_empty() {
            "No Block".to_owned()
        } else {
            names.join("\n")
        }
    };
    let entries = [
        KeyValue::new("Plane", &plane_number),
        KeyValue::new("Name", plane.name().unwrap_or("Reserved")),
        KeyValue::new("Range", &range_number),
        KeyValue::new("Start", &start),
        KeyValue::new("End", &end),
        KeyValue::new("Blocks", &blocks),
    ];

    key_value::render(frame, area, "Selection", 7, &entries, color_theme);
}

fn render_code_point_table(
    frame: &mut Frame,
    area: Rect,
    browse: &BrowseState,
    visible_rows: std::ops::Range<usize>,
    color_theme: &ColorTheme,
) {
    let cursor = browse.cursor();
    let (page_start, page_end) = browse
        .table_page()
        .expect("the code point table has a visible page");
    let mut rows = Vec::with_capacity(visible_rows.len() + 1);
    rows.push(table_column_header(
        usize::try_from(cursor.value() % 16).expect("a table column fits usize"),
        color_theme,
    ));
    rows.extend(visible_rows.map(|row| {
        let row_start = page_start.value() + row as u32 * 16;
        let row_selected = cursor.value() >= row_start && cursor.value() < row_start + 16;
        let row_style = if row_selected {
            color_theme.accent_style()
        } else {
            Style::new().fg(color_theme.muted)
        };
        let mut spans = vec![Span::styled(format!("{row_start:06X} "), row_style)];
        for column in 0..16 {
            let code_point = CodePoint::new(row_start + column as u32)
                .expect("table pages contain valid code points");
            let selected = code_point == cursor;
            let cell = table_cell(code_point);
            spans.push(if selected {
                Span::styled(cell, color_theme.selection.style())
            } else {
                Span::raw(cell)
            });
        }
        Line::from(spans)
    }));

    let title = if browse.is_block_table() {
        "Block Code Points"
    } else {
        "Code Points"
    };
    let range = format!("{page_start}–{page_end}");
    let content = workspace::render_primary_heading(frame, area, title, Some(&range), color_theme);
    frame.render_widget(Paragraph::new(rows), content);
}

fn table_column_header(selected_column: usize, color_theme: &ColorTheme) -> Line<'static> {
    let mut spans = vec![Span::raw("       ")];
    for column in 0..16 {
        let style = if column == selected_column {
            color_theme.accent_style()
        } else {
            Style::new().fg(color_theme.muted)
        };
        spans.push(Span::styled(format!(" {column:X} "), style));
    }
    Line::from(spans)
}

fn table_cell(code_point: CodePoint) -> String {
    let representation = UnicodeDatabase::display_representation(code_point);
    let width = Line::from(representation.as_str()).width();
    let display = if matches!(width, 1 | 2) {
        representation.as_str()
    } else {
        "·"
    };
    let display_width = Line::from(display).width();
    format!(" {display}{}", " ".repeat(2 - display_width))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(0x0041, " A ")]
    #[case(0x4e00, " 一")]
    #[case(0x0301, " ◌́ ")]
    #[case(0x000a, " · ")]
    #[case(0x0378, " · ")]
    #[case(0xd800, " · ")]
    #[case(0xe000, " · ")]
    #[case(0xfdd0, " · ")]
    fn table_cells_use_only_safe_one_or_two_column_representations(
        #[case] value: u32,
        #[case] expected: &str,
    ) {
        let code_point = CodePoint::new(value).unwrap();
        let cell = table_cell(code_point);

        assert_eq!(cell, expected, "{code_point}");
        assert_eq!(Line::from(cell).width(), 3, "{code_point}");
    }

    #[test]
    fn table_header_and_rows_fit_the_minimum_navigator_width() {
        assert_eq!(table_column_header(0, &ColorTheme::default()).width(), 55);

        let cursor = CodePoint::new(0x0041).unwrap();
        let range = PlaneRange::for_code_point(cursor);
        let mut row = format!("{:06X} ", range.start().value());
        for offset in 0..16 {
            let code_point = range.code_point(offset);
            row.push_str(&table_cell(code_point));
        }

        assert_eq!(Line::from(row).width(), 55);
    }
}
