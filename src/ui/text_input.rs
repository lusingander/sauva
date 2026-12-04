use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::ui::{settings::InputCursor, theme::ColorTheme, workspace};

const PREFIX_MINIMUM_WIDTH: u16 = 24;

pub fn render(
    frame: &mut Frame,
    area: Rect,
    input: &tui_input::Input,
    prefix: &str,
    cursor: &InputCursor,
    color_theme: &ColorTheme,
) {
    let content = workspace::primary_canvas(area);
    let prefix_text = if content.width >= PREFIX_MINIMUM_WIDTH {
        prefix
    } else {
        ""
    };
    let prefix_width = Line::from(prefix_text).width();
    let width = usize::from(content.width)
        .saturating_sub(prefix_width)
        .max(1);
    let scroll = match cursor {
        InputCursor::Native => input.visual_scroll(width),
        InputCursor::Text(_) => input.visual_scroll(width.saturating_sub(1).max(1)),
    };
    let input_content = match cursor {
        InputCursor::Native => Line::raw(input.value()),
        InputCursor::Text(text) => {
            let byte_index = input
                .value()
                .char_indices()
                .nth(input.cursor())
                .map_or(input.value().len(), |(index, _)| index);
            let (before, after) = input.value().split_at(byte_index);
            Line::from(vec![Span::raw(before), Span::raw(text), Span::raw(after)])
        }
    };
    let prefix_width = u16::try_from(prefix_width).unwrap_or(content.width);
    let prefix_area = Rect::new(content.x, content.y, prefix_width.min(content.width), 1);
    let input_area = Rect::new(
        prefix_area.right(),
        content.y,
        content.width.saturating_sub(prefix_area.width),
        1,
    );
    frame.render_widget(
        Paragraph::new(prefix_text).style(Style::new().fg(color_theme.muted)),
        prefix_area,
    );
    frame.render_widget(
        Paragraph::new(input_content).scroll((0, scroll as u16)),
        input_area,
    );
    workspace::render_divider(
        frame,
        Rect::new(
            area.x,
            area.bottom().saturating_sub(1),
            area.width.saturating_sub(1),
            1,
        ),
        color_theme,
    );

    if matches!(cursor, InputCursor::Native) {
        let cursor = input.visual_cursor().max(scroll) - scroll;
        frame.set_cursor_position((input_area.x + cursor as u16, input_area.y));
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;

    #[test]
    fn native_cursor_tracks_the_input_after_either_prefix() {
        for prefix in ["Search  ", "Filter  "] {
            let backend = TestBackend::new(60, 2);
            let mut terminal = Terminal::new(backend).unwrap();
            let input = tui_input::Input::new("latin".to_owned()).with_cursor(2);
            terminal
                .draw(|frame| {
                    render(
                        frame,
                        frame.area(),
                        &input,
                        prefix,
                        &InputCursor::Native,
                        &ColorTheme::default(),
                    )
                })
                .unwrap();
            assert!(terminal.backend().cursor_visible());
            assert_eq!(terminal.get_cursor_position().unwrap(), (11, 0).into());
            let line = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .take(60)
                .map(|cell| cell.symbol())
                .collect::<String>();
            assert!(line.contains(&format!("{prefix}latin")));
        }
    }

    fn rendered_input(input: &tui_input::Input, cursor: &InputCursor, width: u16) -> TestBackend {
        let backend = TestBackend::new(width, 3);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                render(
                    frame,
                    frame.area(),
                    input,
                    "Filter  ",
                    cursor,
                    &ColorTheme::default(),
                );
            })
            .unwrap();
        terminal.backend().clone()
    }

    #[test]
    fn text_cursor_is_inserted_without_hiding_input_characters() {
        let input = tui_input::Input::new("abc".to_owned()).with_cursor(1);
        let backend = rendered_input(&input, &InputCursor::Text("|".to_owned()), 12);
        let buffer = backend.buffer();

        assert!(!backend.cursor_visible());
        for (x, symbol) in [(1, "a"), (2, "|"), (3, "b"), (4, "c")] {
            assert_eq!(buffer[(x, 0)].symbol(), symbol);
        }
        assert_eq!(input.value(), "abc");
    }

    #[test]
    fn text_cursor_handles_empty_and_wide_input() {
        let empty = rendered_input(
            &tui_input::Input::default(),
            &InputCursor::Text("|".to_owned()),
            12,
        );
        assert_eq!(empty.buffer()[(1, 0)].symbol(), "|");

        let input = tui_input::Input::new("a界b".to_owned()).with_cursor(2);
        let backend = rendered_input(&input, &InputCursor::Text("|".to_owned()), 12);
        let buffer = backend.buffer();
        assert_eq!(buffer[(1, 0)].symbol(), "a");
        assert_eq!(buffer[(2, 0)].symbol(), "界");
        assert_eq!(buffer[(4, 0)].symbol(), "|");
        assert_eq!(buffer[(5, 0)].symbol(), "b");
    }

    #[test]
    fn text_cursor_remains_visible_at_the_right_edge() {
        let input = tui_input::Input::new("abcde".to_owned());
        let backend = rendered_input(&input, &InputCursor::Text("|".to_owned()), 8);
        let buffer = backend.buffer();
        for (x, symbol) in [(1, "b"), (2, "c"), (3, "d"), (4, "e"), (5, "|")] {
            assert_eq!(buffer[(x, 0)].symbol(), symbol);
        }

        let wide_input = tui_input::Input::new("ab界c".to_owned()).with_cursor(3);
        let backend = rendered_input(&wide_input, &InputCursor::Text("|".to_owned()), 8);
        let buffer = backend.buffer();
        assert_eq!(buffer[(1, 0)].symbol(), "a");
        assert_eq!(buffer[(2, 0)].symbol(), "b");
        assert_eq!(buffer[(3, 0)].symbol(), "界");
        assert_eq!(buffer[(5, 0)].symbol(), "|");
    }
}
