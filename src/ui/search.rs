use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::AppState,
    search::{SearchDirectMatchKind, SearchOutcome, SearchResult},
    ui::{
        layout, padded_line_content_width,
        scrollbar::{self, ViewportScrollbar},
        selectable_list_line, selection_preview,
        settings::UiSettings,
        text_input,
        theme::ColorTheme,
        workspace,
    },
    unicode::UnicodeDatabase,
};

const CHARACTER_COLUMN_WIDTH: usize = 2;
const CODE_POINT_COLUMN_WIDTH: usize = 8;

pub fn render(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    color_theme: &ColorTheme,
    ui: &UiSettings,
) {
    let layout = layout::search(area);
    let search = state
        .search()
        .expect("the search view always has search state");

    if let Some(preview) = layout.preview {
        match search.selected_result() {
            Some(result) => {
                selection_preview::render(
                    frame,
                    preview,
                    result.code_point(),
                    result
                        .preferred_alias_match()
                        .map(|alias_match| alias_match.alias()),
                    state.glyph_preview(),
                    color_theme,
                );
            }
            None => render_empty_preview(frame, preview, color_theme),
        }
    }
    text_input::render(
        frame,
        layout.input,
        search.input(),
        "Search  ",
        &ui.input_cursor,
        color_theme,
    );
    render_results(
        frame,
        layout.results,
        search.outcome(),
        search.selected_index(),
        search.visible_result_range(),
        color_theme,
    );
}

fn render_results(
    frame: &mut Frame,
    area: Rect,
    outcome: &SearchOutcome,
    selected_index: Option<usize>,
    visible_results: std::ops::Range<usize>,
    color_theme: &ColorTheme,
) {
    let results = outcome.results();
    let count = if matches!(outcome, SearchOutcome::Results { .. }) {
        Some(result_count_label(results.len()))
    } else {
        None
    };
    let content =
        workspace::render_primary_heading(frame, area, "Results", count.as_deref(), color_theme);
    let lines = match outcome {
        SearchOutcome::Empty => search_prompt_lines(color_theme),
        SearchOutcome::InvalidNotation(error) => vec![Line::from(format!("Error: {error}"))],
        SearchOutcome::Results { .. } if results.is_empty() => no_results_lines(color_theme),
        SearchOutcome::Results { .. } => visible_results
            .clone()
            .map(|index| {
                let selected = selected_index == Some(index);
                let line = result_line(
                    results[index],
                    outcome.name_query(),
                    padded_line_content_width(usize::from(content.width)) as u16,
                    selected,
                    color_theme,
                );
                selectable_list_line(line, selected, content.width, color_theme.selection)
            })
            .collect(),
    };

    frame.render_widget(Paragraph::new(lines), content);
    frame.render_widget(
        ViewportScrollbar::new(results.len(), visible_results).style(color_theme.border_style()),
        scrollbar::area_for_primary(frame.area(), area, content),
    );
}

pub fn result_count_label(count: usize) -> String {
    let noun = if count == 1 { "result" } else { "results" };
    format!("{count} {noun}")
}

fn search_prompt_lines(color_theme: &ColorTheme) -> Vec<Line<'static>> {
    vec![
        Line::styled(
            "Search by name or alias, code point, or character",
            Style::new().add_modifier(Modifier::BOLD),
        ),
        Line::from(vec![
            Span::styled("Examples", color_theme.heading_style()),
            Span::styled(
                "  rightwards arrow · NULL · U+2192 · →",
                Style::new().fg(color_theme.muted),
            ),
        ]),
    ]
}

fn no_results_lines(color_theme: &ColorTheme) -> Vec<Line<'static>> {
    vec![
        Line::styled(
            "No matching characters",
            Style::new().add_modifier(Modifier::BOLD),
        ),
        Line::styled(
            "Try another name or alias, code point, or character",
            Style::new().fg(color_theme.muted),
        ),
    ]
}

fn result_line(
    result: SearchResult,
    name_query: Option<&str>,
    content_width: u16,
    selected: bool,
    color_theme: &ColorTheme,
) -> Line<'static> {
    let code_point = result.code_point();
    let representation = UnicodeDatabase::display_representation(code_point);
    let representation = representation.as_str();
    let representation_width = Line::from(representation).width();
    let literal_match = result.direct_match() == Some(SearchDirectMatchKind::LiteralCharacter);
    let code_point_match = result.direct_match() == Some(SearchDirectMatchKind::CodePointNotation);
    let match_style = color_theme.match_style(selected);
    let mut spans = Vec::new();
    if matches!(representation_width, 1 | 2) {
        spans.push(match_span(
            representation.to_owned(),
            literal_match,
            match_style,
        ));
        spans.push(Span::raw(
            " ".repeat(CHARACTER_COLUMN_WIDTH - representation_width),
        ));
    } else {
        spans.push(match_span("·".to_owned(), literal_match, match_style));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::raw("  "));

    let code_point_label = code_point.to_string();
    let code_point_padding = CODE_POINT_COLUMN_WIDTH - code_point_label.len();
    spans.push(match_span(code_point_label, code_point_match, match_style));
    spans.push(Span::raw(" ".repeat(code_point_padding)));
    spans.push(Span::raw("  "));

    if !matches!(representation_width, 1 | 2) {
        spans.push(match_span(
            representation.to_owned(),
            literal_match,
            match_style,
        ));
        spans.push(Span::raw(" — "));
    }
    if let Some(alias_match) = result.preferred_alias_match() {
        let alias = alias_match.alias();
        spans.extend(name_spans(alias.name(), name_query, match_style));
        let annotation = format!(" · {} alias", alias.kind().label());
        if Line::from(spans.clone()).width() + Line::from(annotation.as_str()).width()
            <= usize::from(content_width)
        {
            spans.push(Span::styled(
                annotation,
                if selected {
                    Style::new()
                } else {
                    Style::new().fg(color_theme.muted)
                },
            ));
        }
    } else {
        spans.extend(name_spans(
            UnicodeDatabase::primary_name_or_fallback(code_point),
            result.name_match().and(name_query),
            match_style,
        ));
    }

    Line::from(spans)
}

fn match_span(text: String, matched: bool, style: Style) -> Span<'static> {
    if matched {
        Span::styled(text, style)
    } else {
        Span::raw(text)
    }
}

fn name_spans(name: &str, query: Option<&str>, style: Style) -> Vec<Span<'static>> {
    let Some(query) = query else {
        return vec![Span::raw(name.to_owned())];
    };

    let mut spans = Vec::new();
    let mut previous_end = 0;
    for (start, matched) in name.match_indices(query) {
        if previous_end < start {
            spans.push(Span::raw(name[previous_end..start].to_owned()));
        }
        spans.push(Span::styled(matched.to_owned(), style));
        previous_end = start + matched.len();
    }
    if previous_end < name.len() {
        spans.push(Span::raw(name[previous_end..].to_owned()));
    }
    spans
}

fn render_empty_preview(frame: &mut Frame, area: Rect, color_theme: &ColorTheme) {
    let content = workspace::render_rail_heading(frame, area, "Selection", None, color_theme);

    let message = Rect::new(
        content.x,
        content.y + content.height.saturating_sub(1) / 2,
        content.width,
        1.min(content.height),
    );
    frame.render_widget(
        Paragraph::new("No preview")
            .style(Style::new().fg(color_theme.muted))
            .alignment(Alignment::Center),
        message,
    );
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};
    use rstest::rstest;

    use super::*;
    use crate::{
        search::{SearchDirectMatchKind, SearchNameMatchKind},
        unicode::CodePoint,
    };

    #[rstest]
    #[case(0x2192, "→   U+2192    RIGHTWARDS ARROW")]
    #[case(0x3042, "あ  U+3042    HIRAGANA LETTER A")]
    #[case(0x1f600, "😀  U+1F600   GRINNING FACE")]
    #[case(0xd800, "·   U+D800    <SURROGATE> — No Primary Name")]
    #[case(0x115f, "·   U+115F    <DEFAULT IGNORABLE> — HANGUL CHOSEONG FILLER")]
    fn result_lines_align_columns_and_preserve_safe_representations(
        #[case] value: u32,
        #[case] expected: &str,
    ) {
        let result = SearchResult::new_for_test(
            CodePoint::new(value).unwrap(),
            Some(SearchDirectMatchKind::CodePointNotation),
            None,
            None,
        );

        assert_eq!(
            result_line(result, None, u16::MAX, true, &ColorTheme::default()).to_string(),
            expected
        );
    }

    #[test]
    fn highlights_every_match_target_in_a_combined_result() {
        let color_theme = ColorTheme::default();
        let result = SearchResult::new_for_test(
            CodePoint::new(0xface).unwrap(),
            Some(SearchDirectMatchKind::CodePointNotation),
            Some(SearchNameMatchKind::Substring),
            None,
        );
        let line = result_line(result, Some("FACE"), u16::MAX, false, &color_theme);
        let highlighted = line
            .spans
            .iter()
            .filter(|span| span.style == color_theme.match_style(false))
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>();

        assert_eq!(highlighted, ["U+FACE", "FACE"]);
    }

    #[test]
    fn highlights_a_literal_safe_representation_with_the_selected_style() {
        let color_theme = ColorTheme::default();
        let result = SearchResult::new_for_test(
            CodePoint::new(0x200d).unwrap(),
            Some(SearchDirectMatchKind::LiteralCharacter),
            None,
            None,
        );
        let line = result_line(result, None, u16::MAX, true, &color_theme);
        let highlighted = line
            .spans
            .iter()
            .filter(|span| span.style == color_theme.match_style(true))
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>();

        assert_eq!(highlighted, ["·", "<DEFAULT IGNORABLE>"]);
    }

    #[test]
    fn highlights_every_occurrence_in_a_primary_name() {
        let color_theme = ColorTheme::default();
        let spans = name_spans("FACE TO FACE", Some("FACE"), color_theme.match_style(false));
        let highlighted = spans
            .iter()
            .filter(|span| span.style == color_theme.match_style(false))
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>();

        assert_eq!(highlighted, ["FACE", "FACE"]);
    }

    #[test]
    fn alias_annotations_fit_inside_the_result_padding() {
        let color_theme = ColorTheme::default();
        let outcome = crate::search::search("latin capital letter gha");
        let full_width = result_line(
            outcome.results()[0],
            outcome.name_query(),
            u16::MAX,
            true,
            &color_theme,
        )
        .width() as u16;

        for (width, annotation_visible) in [(full_width + 5, false), (full_width + 6, true)] {
            let mut terminal = Terminal::new(TestBackend::new(width, 3)).unwrap();
            terminal
                .draw(|frame| {
                    render_results(frame, frame.area(), &outcome, Some(0), 0..1, &color_theme);
                })
                .unwrap();
            let buffer = terminal.backend().buffer();
            let text = (0..width)
                .map(|x| buffer[(x, 1)].symbol())
                .collect::<String>();
            assert!(text.contains("LATIN CAPITAL LETTER GHA"));
            assert_eq!(text.contains("correction alias"), annotation_visible);
            assert_eq!(text.contains(" · "), annotation_visible);
            assert_eq!(buffer[(2, 1)].symbol(), " ");
            assert_eq!(buffer[(width - 3, 1)].symbol(), " ");
        }
    }

    #[test]
    fn shows_the_matched_alias_before_its_type() {
        let SearchOutcome::Results {
            name_query,
            results,
        } = crate::search::search("latin capital letter gha")
        else {
            panic!("expected alias search results");
        };

        let line = result_line(
            results[0],
            name_query.as_deref(),
            u16::MAX,
            true,
            &ColorTheme::default(),
        );

        assert_eq!(
            line.to_string(),
            "Ƣ   U+01A2    LATIN CAPITAL LETTER GHA · correction alias"
        );
    }

    #[test]
    fn highlights_the_alias_that_caused_the_result() {
        let color_theme = ColorTheme::default();
        let SearchOutcome::Results {
            name_query,
            results,
        } = crate::search::search("null")
        else {
            panic!("expected alias search results");
        };
        let line = result_line(
            results[0],
            name_query.as_deref(),
            u16::MAX,
            false,
            &color_theme,
        );
        let highlighted = line
            .spans
            .iter()
            .filter(|span| span.style == color_theme.match_style(false))
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>();

        assert_eq!(highlighted, ["NULL"]);
    }
}
