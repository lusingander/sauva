use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::AppState,
    inspector::{
        InspectorDisplayMode, InspectorField, InspectorGroup, InspectorSection,
        UNAVAILABLE_ENCODING,
    },
    ui::{
        key_value, layout, padded_line, padded_line_content_width,
        scrollbar::{self, ViewportScrollbar},
        theme::ColorTheme,
        view_has_focus, workspace,
    },
    unicode::CodePoint,
};

const LABEL_WIDTH: usize = 27;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewportMetrics {
    pub viewport_height: usize,
    pub document_height: usize,
    pub field_ranges: Vec<std::ops::Range<usize>>,
    pub groups: Vec<InspectorGroup>,
}

pub fn viewport_metrics(area: Rect, state: &AppState) -> ViewportMetrics {
    let Some(layout) = layout::calculate(area) else {
        return ViewportMetrics::default();
    };
    let details = layout::inspector(layout.main).details;
    let content = content_area(details);
    let document = InspectorDocument::for_code_point(
        state.selected(),
        usize::from(content.width),
        state.inspector().display_mode(),
    );
    ViewportMetrics {
        viewport_height: usize::from(content.height),
        document_height: document.lines.len(),
        field_ranges: document.field_ranges,
        groups: document.groups,
    }
}

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, color_theme: &ColorTheme) {
    let canvas = workspace::primary_canvas(area);
    let mut subject = state.selected().to_string();
    if !state.inspecting_bookmark()
        && let Some(sequence) = state.sequence()
    {
        subject.push_str(&format!(
            " · {}/{}",
            sequence.selected_index() + 1,
            sequence.code_points().len()
        ));
    }
    if state.bookmarks().contains(state.selected()) {
        subject.push_str(" · * Bookmarked");
    }
    let mode = state.inspector().display_mode().label();
    let title = format!("Properties · {subject}");
    let title = if Line::from(title.as_str()).width() + 2 + Line::from(mode).width()
        <= usize::from(canvas.width)
    {
        title
    } else {
        subject
    };
    workspace::render_heading(
        frame,
        Rect::new(canvas.x, canvas.y, canvas.width, canvas.height.min(1)),
        &title,
        Some(mode),
        color_theme,
    );
    let content = content_area(area);
    let document = InspectorDocument::with_color_theme(
        state.selected(),
        usize::from(content.width),
        state.inspector().display_mode(),
        state.inspector().selected_index(),
        color_theme,
        view_has_focus(state),
    );
    let range = state.inspector().visible_range();
    let start = range.start.min(document.lines.len());
    let end = range.end.max(start).min(document.lines.len());
    let lines = document.lines[start..end].to_vec();

    frame.render_widget(Paragraph::new(lines), content);
    frame.render_widget(
        ViewportScrollbar::new(document.lines.len(), start..end).style(color_theme.border_style()),
        scrollbar::area_for_primary(frame.area(), area, content),
    );
}

fn content_area(area: Rect) -> Rect {
    let canvas = workspace::primary_canvas(area);
    Rect::new(
        canvas.x,
        canvas.y.saturating_add(1),
        canvas.width,
        canvas.height.saturating_sub(1),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InspectorDocument {
    lines: Vec<Line<'static>>,
    field_ranges: Vec<std::ops::Range<usize>>,
    groups: Vec<InspectorGroup>,
}

impl InspectorDocument {
    fn for_code_point(code_point: CodePoint, width: usize, mode: InspectorDisplayMode) -> Self {
        Self::with_color_theme(code_point, width, mode, 0, &ColorTheme::default(), true)
    }

    fn with_color_theme(
        code_point: CodePoint,
        width: usize,
        mode: InspectorDisplayMode,
        selected_index: usize,
        color_theme: &ColorTheme,
        focused: bool,
    ) -> Self {
        let mut builder = DocumentBuilder::new(width, color_theme, focused);
        let mut field_ranges = Vec::new();
        let mut groups = Vec::new();
        let fields = InspectorField::for_code_point(code_point, mode);
        for section in [
            InspectorSection::Identity,
            InspectorSection::Classification,
            InspectorSection::Case,
            InspectorSection::Numeric,
            InspectorSection::Encoding,
            InspectorSection::Normalization,
            InspectorSection::Data,
        ] {
            let mut section_fields = fields
                .iter()
                .enumerate()
                .filter(|(_, field)| field.section() == section)
                .peekable();
            if let Some(&(index, _)) = section_fields.peek() {
                builder.section(section.label());
                groups.push(InspectorGroup {
                    first_field: index,
                    heading_line: builder.lines.len() - 1,
                });
            } else if section == InspectorSection::Encoding && code_point.to_char().is_none() {
                builder.section(section.label());
                builder.note(UNAVAILABLE_ENCODING);
            }
            for (index, field) in section_fields {
                let start = builder.lines.len();
                let selected = index == selected_index;
                builder.fields(field.label(), field.values().iter().cloned(), selected);
                field_ranges.push(start..builder.lines.len());
            }
        }

        Self {
            lines: builder.lines,
            field_ranges,
            groups,
        }
    }
}

struct DocumentBuilder {
    lines: Vec<Line<'static>>,
    width: usize,
    label_width: usize,
    color_theme: ColorTheme,
    focused: bool,
}

impl DocumentBuilder {
    fn new(width: usize, color_theme: &ColorTheme, focused: bool) -> Self {
        let label_width = LABEL_WIDTH.min(padded_line_content_width(width).saturating_sub(1));
        Self {
            lines: Vec::new(),
            width,
            label_width,
            color_theme: *color_theme,
            focused,
        }
    }

    fn section(&mut self, label: &str) {
        if !self.lines.is_empty() {
            self.lines.push(Line::from(Span::styled(
                "─".repeat(self.width),
                self.color_theme.border_style(),
            )));
        }
        self.lines.push(Line::from(Span::styled(
            label.to_owned(),
            self.color_theme.heading_style(),
        )));
    }

    fn fields(&mut self, label: &str, values: impl IntoIterator<Item = String>, selected: bool) {
        let selected_style =
            selected.then(|| self.color_theme.selection_colors(self.focused).style());
        let lines = key_value::property_lines(
            label,
            values,
            padded_line_content_width(self.width),
            self.label_width,
            Style::new().fg(self.color_theme.muted),
            Style::new(),
            selected_style,
        );
        self.lines.extend(lines.into_iter().map(|line| {
            let line = padded_line(line, self.width);
            if let Some(style) = selected_style {
                line.style(style)
            } else {
                line
            }
        }));
    }

    fn note(&mut self, text: &str) {
        self.lines.extend(
            key_value::wrap_value(text, padded_line_content_width(self.width))
                .into_iter()
                .map(|line| {
                    padded_line(
                        Line::styled(line, Style::new().fg(self.color_theme.muted)),
                        self.width,
                    )
                }),
        );
    }
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::*;
    use crate::{
        app::{Action, update},
        fixtures,
        graphics::{GraphicsAvailability, GraphicsProtocol},
        preview::GlyphPreviewUpdate,
    };

    #[test]
    fn property_modes_keep_section_order_and_omit_empty_normalization() {
        for (mode, expected) in [
            (
                InspectorDisplayMode::Relevant,
                vec!["Identity", "Classification", "Case", "Encoding", "Data"],
            ),
            (
                InspectorDisplayMode::All,
                vec![
                    "Identity",
                    "Classification",
                    "Case",
                    "Numeric",
                    "Encoding",
                    "Normalization",
                    "Data",
                ],
            ),
        ] {
            let document = InspectorDocument::for_code_point(CodePoint::from('A'), 96, mode);
            let text = document
                .lines
                .iter()
                .map(Line::to_string)
                .collect::<Vec<_>>();
            assert_eq!(
                text.iter()
                    .filter(|line| matches!(
                        line.as_str(),
                        "Identity"
                            | "Classification"
                            | "Case"
                            | "Numeric"
                            | "Encoding"
                            | "Normalization"
                            | "Data"
                    ))
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
                expected,
            );
            assert!(text.iter().any(|line| line.contains("Na — Narrow")));
            assert!(text.iter().any(|line| line.contains("L — Left To Right")));
            assert!(text.iter().any(|line| line.contains("\\u0041")));
            assert_eq!(
                text.iter().any(|line| line.trim_end().ends_with("None")),
                mode == InspectorDisplayMode::All
            );
        }
    }

    #[test]
    fn expands_aliases_and_decomposition_mappings_into_independent_lines() {
        let aliases = InspectorDocument::for_code_point(
            CodePoint::new(0).unwrap(),
            96,
            InspectorDisplayMode::All,
        )
        .lines
        .into_iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>();
        let decomposition = InspectorDocument::for_code_point(
            CodePoint::new(0x00e9).unwrap(),
            96,
            InspectorDisplayMode::All,
        )
        .lines
        .into_iter()
        .map(|line| line.to_string())
        .collect::<Vec<_>>();

        assert!(aliases.iter().any(|line| line.contains("NULL — control")));
        assert!(
            aliases
                .iter()
                .any(|line| line.trim() == "NUL — abbreviation")
        );
        assert!(
            decomposition
                .iter()
                .any(|line| line.contains("U+0065 LATIN SMALL LETTER E"))
        );
        assert!(decomposition.iter().any(|line| {
            line.trim_start()
                .starts_with("U+0301 COMBINING ACUTE ACCENT")
        }));
    }

    #[test]
    fn group_layout_tracks_headings_and_first_fields_after_wrapping() {
        for mode in [InspectorDisplayMode::Relevant, InspectorDisplayMode::All] {
            for (code_point, width) in [(0, 96), (0xe9, 56), (0xd800, 32)] {
                let code_point = CodePoint::new(code_point).unwrap();
                let document = InspectorDocument::for_code_point(code_point, width, mode);
                let fields = InspectorField::for_code_point(code_point, mode);
                let expected = fields
                    .iter()
                    .enumerate()
                    .filter(|(index, field)| {
                        *index == 0 || fields[index - 1].section() != field.section()
                    })
                    .map(|(index, field)| (index, field.section().label()))
                    .collect::<Vec<_>>();

                assert_eq!(document.groups.len(), expected.len());
                for (group, (first_field, label)) in document.groups.iter().zip(expected) {
                    assert_eq!(group.first_field, first_field);
                    assert_eq!(document.lines[group.heading_line].to_string(), label);
                    assert_eq!(
                        document.field_ranges[first_field].start,
                        group.heading_line + 1
                    );
                }
            }
        }
    }

    #[test]
    fn section_jumps_select_properties_and_keep_headings_visible_after_redrawing() {
        use crate::inspector::InspectorMove;

        for mode in [InspectorDisplayMode::Relevant, InspectorDisplayMode::All] {
            for code_point in [CodePoint::from('A'), CodePoint::new(0xd800).unwrap()] {
                let mut state = AppState::with_selected(code_point);
                if mode == InspectorDisplayMode::All {
                    update(&mut state, Action::ToggleInspectorProperties);
                }
                let area = Rect::new(0, 0, 60, 16);
                let fields = InspectorField::for_code_point(code_point, mode);
                let groups = viewport_metrics(area, &state).groups;
                for group in &groups[1..] {
                    let metrics = viewport_metrics(area, &state);
                    update(
                        &mut state,
                        Action::ResizeInspectorViewport {
                            viewport_height: metrics.viewport_height,
                            document_height: metrics.document_height,
                            field_ranges: metrics.field_ranges,
                            groups: metrics.groups,
                        },
                    );
                    update(&mut state, Action::MoveInspector(InspectorMove::NextGroup));
                    let metrics = viewport_metrics(area, &state);
                    update(
                        &mut state,
                        Action::ResizeInspectorViewport {
                            viewport_height: metrics.viewport_height,
                            document_height: metrics.document_height,
                            field_ranges: metrics.field_ranges,
                            groups: metrics.groups,
                        },
                    );
                    assert_eq!(state.inspector().selected_index(), group.first_field);
                    assert!(
                        state
                            .inspector()
                            .visible_range()
                            .contains(&group.heading_line)
                    );
                    update(&mut state, Action::CopyInspectorValue);
                    let request = state.take_clipboard_request().unwrap();
                    assert_eq!(request.label(), fields[group.first_field].label());
                    assert_eq!(request.value(), fields[group.first_field].copy_value());
                }
            }
        }
    }

    #[rstest::rstest]
    fn wrapped_properties_keep_padding_and_the_complete_value(
        #[values(false, true)] focused: bool,
    ) {
        use ratatui::{buffer::Buffer, widgets::Widget};

        let theme = ColorTheme::default();
        let value = "ABCDEFGHIあe\u{0301}JKLMNOPQRST";
        for selected in [false, true] {
            let mut builder = DocumentBuilder::new(12, &theme, focused);
            builder.fields("Value", [value.to_owned()], selected);
            let text = builder.lines[1..]
                .iter()
                .map(|line| line.to_string().trim().to_owned())
                .collect::<String>();
            assert_eq!(text, value);

            for line in builder.lines {
                let area = Rect::new(0, 0, 12, 1);
                let mut buffer = Buffer::empty(area);
                line.render(area, &mut buffer);
                for x in [0, 11] {
                    assert_eq!(buffer[(x, 0)].symbol(), " ");
                    if selected {
                        let colors = theme.selection_colors(focused);
                        assert_eq!(buffer[(x, 0)].bg, colors.bg);
                        assert_eq!(buffer[(x, 0)].fg, colors.fg);
                    }
                }
            }
        }
    }

    #[test]
    fn wraps_values_before_the_viewport_is_applied() {
        let wide = InspectorDocument::for_code_point(
            CodePoint::new(0xd800).unwrap(),
            96,
            InspectorDisplayMode::All,
        );
        let narrow = InspectorDocument::for_code_point(
            CodePoint::new(0xd800).unwrap(),
            56,
            InspectorDisplayMode::All,
        );

        assert!(narrow.lines.len() > wide.lines.len());
        assert_eq!(
            narrow
                .lines
                .iter()
                .filter(|line| line.to_string().contains("Not available"))
                .count(),
            6
        );
        let relevant = InspectorDocument::for_code_point(
            CodePoint::new(0xd800).unwrap(),
            56,
            InspectorDisplayMode::Relevant,
        );
        assert_eq!(
            relevant
                .lines
                .iter()
                .filter(|line| line.to_string().contains("Not available"))
                .count(),
            1
        );
        assert!(
            !relevant
                .lines
                .iter()
                .any(|line| line.to_string() == "Normalization")
        );
    }

    #[test]
    fn property_modes_keep_document_metrics_and_clamp_selection_after_resizing() {
        for (mode, document_height, field_count) in [
            (InspectorDisplayMode::Relevant, 28, 19),
            (InspectorDisplayMode::All, 43, 28),
        ] {
            let mut state = fixtures::startup();
            if mode == InspectorDisplayMode::All {
                update(&mut state, Action::ToggleInspectorProperties);
            }
            update(
                &mut state,
                Action::UpdateGlyphPreview(GlyphPreviewUpdate::Configure {
                    availability: GraphicsAvailability::Available(GraphicsProtocol::Kitty),
                    image_id: None,
                }),
            );
            for (area, viewport_height) in [
                (Rect::new(0, 0, 60, 16), 11),
                (Rect::new(0, 0, 99, 16), 11),
                (Rect::new(0, 0, 100, 30), 25),
                (Rect::new(0, 0, 140, 40), 35),
            ] {
                let metrics = viewport_metrics(area, &state);
                assert_eq!(metrics.viewport_height, viewport_height);
                let expected =
                    if mode == InspectorDisplayMode::All && matches!(area.width, 99 | 140) {
                        41
                    } else {
                        document_height
                    };
                assert_eq!(metrics.document_height, expected, "area: {area:?}");
                assert_eq!(metrics.field_ranges.len(), field_count);
            }
            let metrics = viewport_metrics(Rect::new(0, 0, 100, 16), &state);
            update(
                &mut state,
                Action::ResizeInspectorViewport {
                    viewport_height: metrics.viewport_height,
                    document_height: metrics.document_height,
                    field_ranges: metrics.field_ranges,
                    groups: metrics.groups,
                },
            );
            update(
                &mut state,
                Action::MoveInspector(crate::inspector::InspectorMove::Last),
            );
            assert_eq!(state.inspector().offset(), document_height - 11);
            let metrics = viewport_metrics(Rect::new(0, 0, 140, 60), &state);
            update(
                &mut state,
                Action::ResizeInspectorViewport {
                    viewport_height: metrics.viewport_height,
                    document_height: metrics.document_height,
                    field_ranges: metrics.field_ranges,
                    groups: metrics.groups,
                },
            );
            assert_eq!(state.inspector().offset(), 0);
        }
    }
}
