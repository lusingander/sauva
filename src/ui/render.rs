use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use crate::{
    app::{AppState, FooterStatusLevel, View},
    input::{context_for_state, view_context_for_state},
    keybindings::{Context, ResolvedKeymap},
    ui::{
        bookmarks, browser, copy_dialog, glyph_preview, help, inspector,
        layout::{MINIMUM_SIZE, calculate},
        mapping_dialog, normalization, property, search, sequence,
        settings::UiSettings,
        theme::ColorTheme,
    },
};

pub fn render(
    frame: &mut Frame,
    state: &AppState,
    color_theme: &ColorTheme,
    ui: &UiSettings,
    keymap: &ResolvedKeymap,
) {
    let area = frame.area();
    frame.render_widget(Block::default().style(color_theme.base_style()), area);
    let Some(layout) = calculate(area) else {
        render_size_warning(frame, area, color_theme);
        return;
    };

    render_header(frame, layout.header, state, color_theme);
    if state.help().is_open() {
        help::render(frame, layout.main, state, keymap, color_theme);
    } else if state.property().is_some() {
        property::render(frame, layout.main, state, color_theme);
    } else {
        match state.view() {
            View::Inspector => {
                let inspector_layout = crate::ui::layout::inspector(layout.main);
                if let Some(preview) = inspector_layout.preview {
                    glyph_preview::render(frame, preview, state.glyph_preview(), color_theme);
                }
                inspector::render(frame, inspector_layout.details, state, color_theme);
            }
            View::Browser => browser::render(frame, layout.main, state, color_theme, ui),
            View::Search => search::render(frame, layout.main, state, color_theme, ui),
            View::Bookmarks => bookmarks::render(frame, layout.main, state, color_theme, ui),
            View::Sequence => sequence::render(frame, layout.main, state, color_theme),
            View::Normalization => normalization::render(frame, layout.main, state, color_theme),
        }
        if state.copy_dialog().is_some() {
            copy_dialog::render(frame, layout.main, state, color_theme);
        }
        if state.mapping_dialog().is_some() {
            mapping_dialog::render(frame, layout.main, state, color_theme);
        }
    }
    render_footer(frame, layout.footer, state, keymap, color_theme);
}

fn render_header(frame: &mut Frame, area: Rect, state: &AppState, color_theme: &ColorTheme) {
    let context = context_for_state(state);
    let location = if state.help().is_open() {
        "Help".to_owned()
    } else {
        header_location(state, context)
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" sauva", color_theme.accent_style()),
            Span::styled(format!(" / {location}"), color_theme.base_style()),
        ])),
        area,
    );
}

fn header_location(state: &AppState, context: Context) -> String {
    if context == Context::Property {
        return "Property".to_owned();
    }
    match context {
        Context::Inspector if state.inspecting_bookmark() => "Bookmarks / Inspector".to_owned(),
        Context::Inspector => state.sequence().map_or_else(
            || "Inspector".to_owned(),
            |_| {
                format!(
                    "{} / Inspector",
                    if state.showing_normalization_result() {
                        format!(
                            "Sequence / {} Result",
                            state.normalization().unwrap().form().label()
                        )
                    } else {
                        "Sequence".to_owned()
                    }
                )
            },
        ),
        Context::BrowsePlane => "Browse / Planes".to_owned(),
        Context::BrowseRange => "Browse / Ranges".to_owned(),
        Context::BrowseBlock | Context::BrowseBlockFilter => "Browse / Blocks".to_owned(),
        Context::BookmarksFilter => "Bookmarks".to_owned(),
        Context::BrowseCodePoints => "Browse / Code Points".to_owned(),
        Context::NormalizationResult => format!(
            "Sequence / {} Result",
            state.normalization().unwrap().form().label()
        ),
        Context::Normalization => "Sequence / Normalization".to_owned(),
        Context::CopyDialog | Context::MappingDialog => {
            header_location(state, view_context_for_state(state))
        }
        _ => help::context_label(context).to_owned(),
    }
}

fn render_size_warning(frame: &mut Frame, area: Rect, color_theme: &ColorTheme) {
    let (minimum_width, minimum_height) = MINIMUM_SIZE;
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " sauva",
            color_theme.accent_style(),
        ))),
        Rect::new(area.x, area.y, area.width, area.height.min(1)),
    );

    let content = Rect::new(
        area.x.saturating_add(1),
        area.y.saturating_add(2),
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    );
    let label = Style::new().fg(color_theme.muted);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                "Terminal too small",
                Style::new()
                    .fg(color_theme.status.warning)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::default(),
            Line::from(vec![
                Span::styled("Required  ", label),
                Span::raw(format!("{minimum_width} × {minimum_height}")),
            ]),
            Line::from(vec![
                Span::styled("Current   ", label),
                Span::raw(format!("{} × {}", area.width, area.height)),
            ]),
        ]),
        content,
    );
}

fn render_footer(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    keymap: &ResolvedKeymap,
    color_theme: &ColorTheme,
) {
    if let Some(status) = state.footer_status() {
        let fg = match status.level() {
            FooterStatusLevel::Info => color_theme.status.info,
            FooterStatusLevel::Warning => color_theme.status.warning,
        };
        frame.render_widget(
            Paragraph::new(format!(" {} ", status.message())).style(Style::new().fg(fg)),
            area,
        );
        return;
    }

    let context = if state.help().is_open() {
        Context::Help
    } else {
        context_for_state(state)
    };
    let content = help::footer(context, state, area.width, keymap, color_theme);
    frame.render_widget(Paragraph::new(content.left), area);
    frame.render_widget(
        Paragraph::new(content.right).alignment(Alignment::Right),
        area,
    );
}

#[cfg(test)]
mod tests {
    use crate::unicode::CodePoint;
    use ratatui::{
        Terminal,
        backend::TestBackend,
        buffer::Buffer,
        style::{Color, Modifier},
    };

    use super::*;
    use crate::{
        app::{Action, update},
        browser::BrowseMove,
        fixtures,
        inspector::InspectorMove,
        ui::inspector,
        ui::layout::{
            MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE, browser_list_height, search_result_height,
            sequence_list_height,
        },
        ui::theme::{DifferenceColors, InactiveSelectionColors, SelectionColors, StatusColors},
    };

    #[rstest::rstest]
    #[case("", false, 0, 100, 30, "browse_block_filter_empty_standard")]
    #[case("latin", false, 0, 100, 30, "browse_block_filter_results_standard")]
    #[case(
        "not a block",
        false,
        0,
        100,
        30,
        "browse_block_filter_no_results_standard"
    )]
    #[case("a", true, 15, 60, 16, "browse_block_filter_results_minimum_scrolled")]
    #[case(
        "not a block",
        false,
        0,
        60,
        16,
        "browse_block_filter_no_results_minimum"
    )]
    #[case("arrows", false, 0, 140, 40, "browse_block_filter_results_wide")]
    #[case("latin", true, 0, 100, 30, "browse_block_filter_applied_standard")]
    #[case(
        "not a block",
        true,
        0,
        60,
        16,
        "browse_block_filter_applied_no_results_minimum"
    )]
    fn renders_block_filter(
        #[case] query: &str,
        #[case] applied: bool,
        #[case] moves: usize,
        #[case] width: u16,
        #[case] height: u16,
        #[case] name: &str,
    ) {
        let mut state = fixtures::browse_block_filter(query);
        if applied {
            update(&mut state, Action::ApplyBlockFilter);
        }
        update(
            &mut state,
            Action::ResizeBrowserViewport(browser_list_height(Rect::new(0, 0, width, height))),
        );
        for _ in 0..moves {
            update(&mut state, Action::MoveBrowser(BrowseMove::Down));
        }
        insta::assert_snapshot!(name, render_to_text(&state, width, height));
    }

    #[test]
    fn block_filter_editing_has_no_selection_and_applying_restores_list_space_and_focus() {
        let theme = test_color_theme();
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let mut state = fixtures::browse_block_filter("latin");
            let resize =
                Action::ResizeBrowserViewport(browser_list_height(Rect::new(0, 0, width, height)));
            update(&mut state, resize.clone());
            let editing = render_to_buffer(&state, width, height, &theme);
            assert!(
                !editing
                    .content
                    .iter()
                    .any(|cell| cell.bg == theme.selection.bg)
            );
            let editing_height = state.browse().unwrap().visible_list_items().unwrap().len();
            let editing_text = render_to_text(&state, width, height);
            assert!(
                editing_text
                    .lines()
                    .nth(4)
                    .unwrap()
                    .split('│')
                    .next()
                    .unwrap()
                    .trim_end()
                    .ends_with(&format!(
                        "{} / {} blocks",
                        state.browse().unwrap().block_count(),
                        crate::unicode::UnicodeDatabase::blocks().len()
                    ))
            );
            if width >= 100 {
                assert!(editing_text.contains("No block selected"));
            }

            update(&mut state, Action::ApplyBlockFilter);
            update(&mut state, resize);
            let applied = render_to_buffer(&state, width, height, &theme);
            assert_eq!(applied[(3, 3)].bg, theme.selection.bg);
            let text = render_to_text(&state, width, height);
            let heading = text
                .lines()
                .nth(2)
                .unwrap()
                .split('│')
                .next()
                .unwrap()
                .trim();
            assert!(heading.starts_with("Blocks  "));
            assert!(heading.ends_with(&format!(
                "Filter: latin · {} / {} blocks",
                state.browse().unwrap().block_count(),
                crate::unicode::UnicodeDatabase::blocks().len()
            )));
            assert!(!text.contains("No block selected"));
            assert!(state.browse().unwrap().visible_list_items().unwrap().len() >= editing_height);
            if (width, height) == MINIMUM_SIZE {
                assert_eq!(editing_height, 9);
                assert_eq!(state.browse().unwrap().visible_list_items(), Some(0..10));
            }
        }
    }

    #[test]
    fn applied_block_filter_clips_only_the_query_and_reopens_the_full_input() {
        for query in ["long query ".repeat(20), "界e\u{301}".repeat(40)] {
            for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
                let mut state = fixtures::browse_block_filter_applied(&query);
                let text = render_to_text(&state, width, height);
                let list_heading = text
                    .lines()
                    .nth(2)
                    .unwrap()
                    .split('│')
                    .next()
                    .unwrap()
                    .trim();
                assert!(list_heading.starts_with("Blocks  "));
                assert!(list_heading.contains("Filter: "));
                assert!(list_heading.ends_with(&format!(
                    "0 / {} blocks",
                    crate::unicode::UnicodeDatabase::blocks().len()
                )));
                assert!(list_heading.contains("… · "));
                update(&mut state, Action::OpenBlockFilter);
                assert_eq!(
                    state.browse().unwrap().block_filter().unwrap().value(),
                    query
                );
                assert!(
                    render_to_text(&state, width, height)
                        .lines()
                        .nth(2)
                        .unwrap()
                        .contains("Filter  ")
                );
            }
        }
    }

    #[test]
    fn block_filter_cursor_is_visible_only_while_editing() {
        for cursor in [
            crate::ui::settings::InputCursor::Native,
            crate::ui::settings::InputCursor::Text("|".to_owned()),
        ] {
            let mut state = fixtures::browse_block_filter("latin");
            let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
            let ui = UiSettings {
                input_cursor: cursor.clone(),
                ..UiSettings::default()
            };
            for (action, editing) in [
                (Action::ApplyBlockFilter, false),
                (Action::OpenBlockFilter, true),
            ] {
                update(&mut state, action);
                terminal
                    .draw(|frame| {
                        render(
                            frame,
                            &state,
                            &ColorTheme::default(),
                            &ui,
                            &ResolvedKeymap::default(),
                        )
                    })
                    .unwrap();
                assert_eq!(
                    terminal.backend().cursor_visible(),
                    editing && matches!(cursor, crate::ui::settings::InputCursor::Native)
                );
                let input_row = (0..59)
                    .map(|x| terminal.backend().buffer()[(x, 2)].symbol())
                    .collect::<String>();
                assert_eq!(
                    input_row.contains('|'),
                    editing && matches!(cursor, crate::ui::settings::InputCursor::Text(_))
                );
            }
        }
    }

    #[rstest::rstest]
    #[case(
        0x200d,
        crate::inspector::InspectorFieldId::DefaultIgnorable,
        100,
        30,
        false,
        "property_page_standard"
    )]
    #[case(
        0x301,
        crate::inspector::InspectorFieldId::CanonicalCombiningClass,
        60,
        16,
        false,
        "property_page_minimum"
    )]
    #[case(
        0xe9,
        crate::inspector::InspectorFieldId::GeneralCategory,
        60,
        16,
        true,
        "property_page_reference_minimum"
    )]
    fn property_page_keeps_its_subject_visible_while_scrolling(
        #[case] value: u32,
        #[case] field_id: crate::inspector::InspectorFieldId,
        #[case] width: u16,
        #[case] height: u16,
        #[case] at_end: bool,
        #[case] snapshot: &str,
    ) {
        use crate::{inspector::InspectorField, unicode::CodePoint, viewport::DocumentMove};
        let mut state = AppState::with_selected(CodePoint::new(value).unwrap());
        synchronize_inspector(&mut state, width, height);
        let fields =
            InspectorField::for_code_point(state.selected(), state.inspector().display_mode());
        let index = fields
            .iter()
            .position(|field| field.id() == field_id)
            .unwrap();
        for _ in 0..index {
            update(&mut state, Action::MoveInspector(InspectorMove::NextField));
        }
        update(&mut state, Action::OpenProperty);
        synchronize_property(&mut state, width, height);
        if at_end {
            update(&mut state, Action::MoveProperty(DocumentMove::Last));
        }
        let theme = test_color_theme();
        let buffer = render_to_buffer(&state, width, height, &theme);
        let text = buffer_to_text(&buffer);
        let label = state.property().unwrap().field().label();
        assert_eq!(text.lines().next().unwrap(), " sauva / Property");
        let heading = text.lines().nth(2).unwrap();
        assert!(heading.contains(&format!("{label} · {}", state.selected())));
        assert_eq!(buffer.cell((1, 2)).unwrap().fg, theme.heading);
        if at_end {
            assert!(!text.contains("Current value"));
            assert!(text.contains("Reference\n"));
        } else {
            assert!(text.contains("Current value"));
        }
        assert!(!text.contains("lines"));
        insta::assert_snapshot!(snapshot, text);
    }

    #[rstest::rstest]
    #[case(100, 30)]
    #[case(60, 16)]
    fn bookmark_details_and_sort_labels_fit_the_list_layout(
        #[case] width: u16,
        #[case] height: u16,
    ) {
        let mut state = AppState::default();
        state.set_bookmarks(vec![crate::bookmarks::Bookmark::new(
            crate::unicode::CodePoint::from('→'),
            jiff::Timestamp::UNIX_EPOCH,
        )]);
        update(&mut state, Action::OpenBookmarks);
        update(
            &mut state,
            Action::ResizeBookmarksViewport(crate::ui::layout::bookmarks_list_height(Rect::new(
                0, 0, width, height,
            ))),
        );
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        let ui = UiSettings {
            bookmark_date_format: "2026-10-16 14:32 JST".to_owned(),
            ..UiSettings::default()
        };
        terminal
            .draw(|frame| {
                render(
                    frame,
                    &state,
                    &ColorTheme::default(),
                    &ui,
                    &ResolvedKeymap::default(),
                )
            })
            .unwrap();
        let text = buffer_to_text(terminal.backend().buffer());
        assert_eq!(text.matches("2026-10-16 14:32 JST").count(), 1);
        assert!(text.contains("Added at"));
        assert!(text.contains("RIGHTWARDS ARROW"));
        insta::assert_snapshot!(format!("bookmarks_{width}x{height}"), text);
        for label in [
            "Oldest first",
            "Code point asc",
            "Code point desc",
            "Newest first",
        ] {
            update(&mut state, Action::SwitchBookmarkSort);
            let text = render_to_text(&state, width, height);
            assert!(text.lines().nth(2).unwrap().contains(label), "{text}");
        }
    }

    #[rstest::rstest]
    #[case("latin", false, 100, 30, "bookmark_filter_editing_standard")]
    #[case("latin", false, 60, 16, "bookmark_filter_editing_minimum")]
    #[case("latin", true, 100, 30, "bookmark_filter_applied_standard")]
    #[case("no matches", false, 100, 30, "bookmark_filter_no_results_standard")]
    #[case(
        "no matches",
        true,
        60,
        16,
        "bookmark_filter_applied_no_results_minimum"
    )]
    fn renders_bookmark_filter(
        #[case] query: &str,
        #[case] applied: bool,
        #[case] width: u16,
        #[case] height: u16,
        #[case] snapshot: &str,
    ) {
        let mut state = fixtures::bookmark_filter(query);
        if applied {
            update(&mut state, Action::ApplyBookmarkFilter);
        }
        let ui = UiSettings {
            bookmark_date_format: "Saved date".to_owned(),
            ..UiSettings::default()
        };
        let buffer = render_to_buffer_with_ui(&state, width, height, &ColorTheme::default(), &ui);
        insta::assert_snapshot!(snapshot, buffer_to_text(&buffer));
    }

    #[test]
    fn bookmark_filter_hides_selection_while_editing_and_preserves_empty_states() {
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let mut state = fixtures::bookmark_filter("latin");
            let theme = test_color_theme();
            let editing = render_to_buffer(&state, width, height, &theme);
            assert!(
                !editing
                    .content
                    .iter()
                    .any(|cell| cell.bg == theme.selection.bg)
            );
            assert!(!buffer_to_text(&editing).contains("Added at"));
            update(&mut state, Action::ApplyBookmarkFilter);
            let applied = render_to_buffer(&state, width, height, &theme);
            assert!(
                applied
                    .content
                    .iter()
                    .any(|cell| cell.bg == theme.selection.bg)
            );
            assert!(buffer_to_text(&applied).contains("Added at"));
            update(&mut state, Action::OpenBookmarkFilter);
            update(
                &mut state,
                Action::EditBookmarkFilter(tui_input::InputRequest::InsertChar('!')),
            );
            assert!(render_to_text(&state, width, height).contains("No matching bookmarks"));
            state.set_bookmarks(Vec::new());
            let text = render_to_text(&state, width, height);
            assert!(text.contains("No bookmarks yet"));
            assert!(!text.contains("No matching bookmarks"));
        }
    }

    #[test]
    fn applied_bookmark_filter_clips_query_and_keeps_counts_and_sort_visible() {
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let query = "界e\u{301}".repeat(40);
            let mut state = fixtures::bookmark_filter_applied(&query);
            let text = render_to_text(&state, width, height);
            let heading = text
                .lines()
                .nth(2)
                .unwrap()
                .split('│')
                .next()
                .unwrap()
                .trim();
            assert!(heading.starts_with("Bookmarks  "));
            assert!(heading.contains("Filter: "));
            assert!(heading.contains("… · "));
            assert!(heading.ends_with("0 / 9 bookmarks · Newest first"));
            update(&mut state, Action::OpenBookmarkFilter);
            assert_eq!(state.bookmarks().filter().unwrap().value(), query);
        }
    }

    #[test]
    fn bookmarking_changes_the_fixed_inspector_heading_without_moving_its_properties() {
        let mut state = AppState::default();
        let before = render_to_text(&state, 60, 16);
        state.set_bookmarks(vec![crate::bookmarks::Bookmark::new(
            state.selected(),
            jiff::Timestamp::UNIX_EPOCH,
        )]);
        let after = render_to_text(&state, 60, 16);
        assert!(
            after
                .lines()
                .nth(2)
                .unwrap()
                .contains("U+0041 · * Bookmarked")
        );
        assert_eq!(
            before.lines().skip(3).collect::<Vec<_>>(),
            after.lines().skip(3).collect::<Vec<_>>()
        );
        update(&mut state, Action::OpenBookmarks);
        state.set_bookmarks(Vec::new());
        let empty = render_to_text(&state, 100, 30);
        assert!(empty.contains("No bookmarks yet"));
        assert!(
            crate::ui::glyph_preview_request(
                Rect::new(0, 0, 100, 30),
                &state,
                &UiSettings::default()
            )
            .is_none()
        );
    }

    #[test]
    fn long_inspector_subject_keeps_its_position_bookmark_and_mode_visible() {
        let mut state = AppState::with_sequence("\u{10ffff}".repeat(10_000));
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Last),
        );
        update(&mut state, Action::InspectSequenceCodePoint);
        state.set_bookmarks(vec![crate::bookmarks::Bookmark::new(
            state.selected(),
            jiff::Timestamp::UNIX_EPOCH,
        )]);
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let text = render_after_inspector_move(&state, width, height, InspectorMove::Last);
            let heading = text.lines().nth(2).unwrap();
            for label in ["U+10FFFF", "10000/10000", "* Bookmarked", "Relevant"] {
                assert!(heading.contains(label), "{heading}");
            }
        }
    }

    #[test]
    fn mapping_dialog_standard() {
        let state = fixtures::mapping_dialog(
            CodePoint::from('ß'),
            crate::inspector::InspectorFieldId::UppercaseMapping,
        );
        insta::assert_snapshot!(render_to_text(&state, 100, 30));
    }

    #[rstest::rstest]
    fn inspector_dialogs_keep_the_background_selection_inactive(
        #[values(false, true)] mapping: bool,
    ) {
        let theme = test_color_theme();
        let mut state = fixtures::mapping_dialog(
            CodePoint::from('ß'),
            crate::inspector::InspectorFieldId::UppercaseMapping,
        );
        update(&mut state, Action::CloseMappingDialog);
        let before = render_to_buffer(&state, 100, 30, &theme);
        let selected_rows = (1..29)
            .filter(|&y| before[(1, y)].bg == theme.selection.bg)
            .collect::<Vec<_>>();
        assert_eq!(selected_rows.len(), 3);

        update(
            &mut state,
            if mapping {
                Action::ActivateInspectorField
            } else {
                Action::OpenCopyDialog
            },
        );
        let background = render_to_buffer(&state, 100, 30, &theme);
        for y in selected_rows {
            assert_eq!(background[(1, y)].fg, theme.inactive_selection.fg);
            assert_eq!(background[(1, y)].bg, theme.inactive_selection.bg);
        }
        if mapping {
            assert!(
                background
                    .content
                    .iter()
                    .any(|cell| cell.bg == theme.selection.bg)
            );
        }

        update(
            &mut state,
            if mapping {
                Action::CloseMappingDialog
            } else {
                Action::CloseCopyDialog
            },
        );
        assert_eq!(render_to_buffer(&state, 100, 30, &theme), before);
    }

    #[test]
    fn mapping_dialog_combining_minimum() {
        let mut state = fixtures::mapping_dialog(
            CodePoint::from('é'),
            crate::inspector::InspectorFieldId::Decomposition,
        );
        update(
            &mut state,
            Action::MoveMappingDialog(crate::mapping_dialog::MappingMove::Next),
        );
        let text = render_to_text(&state, 60, 16);
        assert!(text.contains("◌́"));
        assert!(text.contains("Enter Inspect"));
        assert!(text.contains("Esc Cancel"));
        insta::assert_snapshot!(text);
    }

    #[test]
    fn mapping_dialog_long_minimum() {
        let mut state = fixtures::mapping_dialog(
            CodePoint::from('ﷺ'),
            crate::inspector::InspectorFieldId::Decomposition,
        );
        update(
            &mut state,
            Action::MoveMappingDialog(crate::mapping_dialog::MappingMove::Last),
        );
        let text = render_to_text(&state, 60, 16);
        assert!(text.contains("18  U+0645"));
        insta::assert_snapshot!(text);
    }

    #[test]
    fn copy_dialog_sequence_standard() {
        let state = sequence_copy_dialog();
        insta::assert_snapshot!(render_to_text(&state, 100, 30));
    }

    #[rstest::rstest]
    #[case(Context::Sequence)]
    #[case(Context::Normalization)]
    #[case(Context::NormalizationResult)]
    fn copy_dialogs_switch_only_the_background_selection_colors(#[case] context: Context) {
        let theme = test_color_theme();
        let mut state = fixtures::sequence();
        update(&mut state, Action::ResizeSequenceViewport(26));
        if context != Context::Sequence {
            update(&mut state, Action::OpenNormalization);
            if context == Context::NormalizationResult {
                update(&mut state, Action::InspectNormalizationResult);
                update(&mut state, Action::ResizeSequenceViewport(26));
            }
        }
        let before = render_to_buffer(&state, 100, 30, &theme);
        let selection = before
            .content
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.bg == theme.selection.bg)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        assert!(!selection.is_empty());

        update(&mut state, Action::OpenCopyDialog);
        let background = render_to_buffer(&state, 100, 30, &theme);
        for index in selection {
            let cell = &background.content[index];
            assert_eq!(cell.fg, theme.inactive_selection.fg);
            assert_eq!(cell.bg, theme.inactive_selection.bg);
            assert_eq!(cell.symbol(), before.content[index].symbol());
        }
        if context != Context::Normalization {
            assert!(
                background
                    .content
                    .iter()
                    .any(|cell| cell.bg == theme.selection.bg)
            );
        } else {
            for (x, y) in [(2, 3), (2, 4)] {
                assert_eq!(background[(x, y)], before[(x, y)]);
                assert_eq!(background[(x, y)].bg, theme.difference.bg);
            }
        }

        update(&mut state, Action::CloseCopyDialog);
        assert_eq!(render_to_buffer(&state, 100, 30, &theme), before);
    }

    #[test]
    fn copy_dialog_sequence_minimum() {
        let mut state = sequence_copy_dialog();
        let text = render_to_text(&state, 60, 16);
        let footer = text.lines().last().unwrap();
        assert!(footer.contains("Enter Copy"));
        assert!(footer.contains("Esc Cancel"));
        assert!(footer.contains("F1 Help"));
        insta::assert_snapshot!(text);

        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::First),
        );
        let theme = ColorTheme::default();
        let buffer = render_to_buffer(&state, 60, 16, &theme);
        let text = buffer_to_text(&buffer);
        let (row, line) = text
            .lines()
            .enumerate()
            .find(|(_, line)| line.contains("Target"))
            .unwrap();
        let label = line.find("Target").unwrap() as u16;
        let value = line.find("Code Point").unwrap() as u16;
        assert_ne!(
            buffer.cell((label, row as u16)).unwrap().bg,
            theme.selection.bg
        );
        assert_eq!(
            buffer.cell((value, row as u16)).unwrap().bg,
            theme.selection.bg
        );
    }

    #[test]
    fn copy_dialog_normalization_result_minimum() {
        let mut state = AppState::with_sequence("A\u{0301}ﬃ👩‍💻".to_owned());
        update(&mut state, Action::OpenNormalization);
        update(
            &mut state,
            Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
        );
        update(
            &mut state,
            Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
        );
        update(&mut state, Action::InspectNormalizationResult);
        update(&mut state, Action::ResizeSequenceViewport(10));
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Last),
        );
        update(&mut state, Action::OpenCopyDialog);
        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::Last),
        );
        let text = render_to_text(&state, 60, 16);
        insta::assert_snapshot!(text);
    }

    #[test]
    fn copy_dialog_failure_minimum() {
        let mut state = sequence_copy_dialog();
        update(
            &mut state,
            Action::CompleteCopyDialog(crate::app::FooterStatus::warning("Clipboard is busy")),
        );
        let text = render_to_text(&state, 60, 16);
        assert!(text.lines().last().unwrap().contains("Clipboard is busy"));
        insta::assert_snapshot!(text);
    }

    #[test]
    fn copy_dialog_help_standard() {
        let mut state = sequence_copy_dialog();
        update(&mut state, Action::ToggleHelp);
        let text = render_to_text(&state, 100, 30);
        assert!(text.contains("Keybindings · Copy Dialog"));
        assert!(text.contains("Copy the selected target and format"));
        insta::assert_snapshot!(text);
    }

    #[test]
    fn copy_dialog_formats_show_inline_previews_at_the_minimum_screen_size() {
        let mut state = sequence_copy_dialog();
        for (label, expected) in [
            ("Text", "A\u{301}"),
            ("JSON String", r#""A\u0301""#),
            ("Rust String", r#""A\u{301}""#),
            ("Code Point List", "U+0041 U+0301"),
            ("UTF-8 Hex", "41 CC 81"),
            ("UTF-16 Units", "0041 0301"),
        ] {
            let text = render_to_text(&state, 60, 16);
            assert!(text.contains(&format!("< {label} >")), "{text}");
            assert!(text.contains(&format!("Preview  {expected}")), "{text}");
            assert!(
                text.lines().last().unwrap().contains("h/l Format"),
                "{text}"
            );
            update(
                &mut state,
                Action::MoveCopyDialog(crate::copy_dialog::CopyMove::NextFormat),
            );
        }
    }

    #[test]
    fn copy_dialog_inspector_minimum() {
        let mut state = AppState::with_selected(CodePoint::from('😀'));
        update(&mut state, Action::OpenCopyDialog);
        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::NextFormat),
        );
        let text = render_to_text(&state, 60, 16);
        assert!(text.contains("Target   Code Point"));
        assert!(text.contains(r#""\uD83D\uDE00""#));
        assert!(!text.lines().last().unwrap().contains("Target"));
        insta::assert_snapshot!(text);
    }

    #[test]
    fn copy_dialog_surrogate_minimum() {
        let mut state = AppState::with_selected(CodePoint::new(0xd800).unwrap());
        update(&mut state, Action::OpenCopyDialog);
        let text = render_to_text(&state, 60, 16);
        let dialog = text
            .lines()
            .skip_while(|line| !line.contains("┌ Copy"))
            .take_while(|line| !line.contains('└'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(dialog.contains("Format   Code Point List"));
        assert!(!dialog.contains("Not available"));
        assert!(!dialog.contains("surrogate"));
        let footer = text.lines().last().unwrap();
        assert!(!footer.contains("Target"));
        assert!(!footer.contains("Format"));
        insta::assert_snapshot!(text);
    }

    #[test]
    fn copy_dialog_normalization_comparison_minimum() {
        let mut state = AppState::with_sequence("A\u{301}ﬃ".to_owned());
        update(&mut state, Action::OpenNormalization);
        for _ in 0..2 {
            update(
                &mut state,
                Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
            );
        }
        update(&mut state, Action::OpenCopyDialog);
        for _ in 0..2 {
            update(
                &mut state,
                Action::MoveCopyDialog(crate::copy_dialog::CopyMove::NextFormat),
            );
        }
        let text = render_to_text(&state, 60, 16);
        assert!(text.contains(r#""\u{C1}ffi""#));
        assert!(!text.lines().last().unwrap().contains("Target"));
        insta::assert_snapshot!(text);
    }

    fn sequence_copy_dialog() -> AppState {
        let mut state = fixtures::sequence();
        update(&mut state, Action::ResizeSequenceViewport(25));
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Next),
        );
        update(&mut state, Action::OpenCopyDialog);
        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::Next),
        );
        state
    }

    #[test]
    fn result_inspector_breadcrumb_preserves_sequence_parent() {
        let mut state = AppState::with_sequence("A\u{0301}".to_owned());
        update(&mut state, Action::OpenNormalization);
        update(&mut state, Action::InspectNormalizationResult);
        update(&mut state, Action::InspectSequenceCodePoint);
        let text = render_to_text(&state, 60, 16);
        let header = text.lines().next().unwrap().to_owned();
        assert!(
            header.contains("sauva / Sequence / NFC Result / Inspector"),
            "{header}"
        );
        assert!(
            text.lines()
                .nth(2)
                .unwrap()
                .contains("Properties · U+00C1 · 1/1")
        );
    }

    #[test]
    fn normalization_help_uses_the_screen_name_not_the_breadcrumb() {
        let mut state = AppState::with_sequence("A\u{0301}".to_owned());
        update(&mut state, Action::OpenNormalization);
        update(&mut state, Action::ToggleHelp);
        let text = render_to_text(&state, 100, 30);
        assert_eq!(text.lines().next().unwrap(), " sauva / Help");
        assert!(text.contains("Keybindings · Normalization"));
        assert!(!text.contains("Sequence / Normalization"));
    }

    fn render_to_text(state: &AppState, width: u16, height: u16) -> String {
        let buffer = render_to_buffer(state, width, height, &ColorTheme::default());
        buffer_to_text(&buffer)
    }

    fn render_to_buffer(
        state: &AppState,
        width: u16,
        height: u16,
        color_theme: &ColorTheme,
    ) -> Buffer {
        render_to_buffer_with_ui(state, width, height, color_theme, &UiSettings::default())
    }

    fn render_to_buffer_with_ui(
        state: &AppState,
        width: u16,
        height: u16,
        color_theme: &ColorTheme,
        ui: &UiSettings,
    ) -> Buffer {
        let mut state = state.clone();
        let keymap = ResolvedKeymap::default();
        synchronize_inspector(&mut state, width, height);
        synchronize_property(&mut state, width, height);
        synchronize_help(&mut state, width, height, &keymap);
        if let Some(dialog) = state.mapping_dialog() {
            let height = mapping_dialog::viewport_height(
                Rect::new(0, 0, width, height),
                dialog.code_points().len(),
            );
            update(&mut state, Action::ResizeMappingDialogViewport(height));
        }
        update(
            &mut state,
            Action::ResizeBrowserViewport(browser_list_height(Rect::new(0, 0, width, height))),
        );
        update(
            &mut state,
            Action::ResizeSearchViewport(search_result_height(Rect::new(0, 0, width, height))),
        );
        update(
            &mut state,
            Action::ResizeBookmarksViewport(crate::ui::layout::bookmarks_list_height(Rect::new(
                0, 0, width, height,
            ))),
        );
        update(
            &mut state,
            Action::ResizeSequenceViewport(sequence_list_height(Rect::new(0, 0, width, height))),
        );
        if state.showing_normalization_result() && state.view() == View::Sequence {
            let (original, result) = crate::ui::normalization_result::viewport_heights(
                Rect::new(0, 0, width, height),
                &state,
            );
            update(
                &mut state,
                Action::ResizeNormalizationOriginalViewport(original),
            );
            update(&mut state, Action::ResizeSequenceViewport(result));
        }
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| render(frame, &state, color_theme, ui, &keymap))
            .unwrap();

        terminal.backend().buffer().clone()
    }

    fn synchronize_inspector(state: &mut AppState, width: u16, height: u16) {
        let metrics = inspector::viewport_metrics(Rect::new(0, 0, width, height), state);
        update(
            state,
            Action::ResizeInspectorViewport {
                viewport_height: metrics.viewport_height,
                document_height: metrics.document_height,
                field_ranges: metrics.field_ranges,
                groups: metrics.groups,
            },
        );
    }

    fn synchronize_property(state: &mut AppState, width: u16, height: u16) {
        if state.property().is_none() {
            return;
        }
        let (viewport_height, document_height) =
            crate::ui::property::viewport_metrics(Rect::new(0, 0, width, height), state);
        update(
            state,
            Action::ResizePropertyViewport {
                viewport_height,
                document_height,
            },
        );
    }

    fn synchronize_help(state: &mut AppState, width: u16, height: u16, keymap: &ResolvedKeymap) {
        if !state.help().is_open() {
            return;
        }
        let metrics = help::viewport_metrics(Rect::new(0, 0, width, height), state, keymap);
        update(
            state,
            Action::ResizeHelpViewport {
                viewport_height: metrics.viewport_height,
                document_height: metrics.document_height,
            },
        );
    }

    fn render_after_inspector_move(
        state: &AppState,
        width: u16,
        height: u16,
        movement: InspectorMove,
    ) -> String {
        let mut state = state.clone();
        synchronize_inspector(&mut state, width, height);
        update(&mut state, Action::MoveInspector(movement));
        render_to_text(&state, width, height)
    }

    fn buffer_to_text(buffer: &Buffer) -> String {
        let area = buffer.area;
        (area.y..area.bottom())
            .map(|y| {
                let line = (area.x..area.right())
                    .filter_map(|x| buffer.cell((x, y)))
                    .map(|cell| cell.symbol())
                    .collect::<String>();
                line.trim_end().to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn test_color_theme() -> ColorTheme {
        ColorTheme {
            fg: Color::White,
            bg: Color::Blue,
            muted: Color::Magenta,
            accent: Color::Green,
            heading: Color::Cyan,
            border: Color::DarkGray,
            r#match: Color::LightGreen,
            key: Color::LightRed,
            link: Color::LightBlue,
            selection: SelectionColors {
                fg: Color::White,
                bg: Color::DarkGray,
            },
            inactive_selection: InactiveSelectionColors {
                fg: Color::LightCyan,
                bg: Color::Red,
            },
            difference: DifferenceColors {
                fg: Color::Black,
                bg: Color::Yellow,
            },
            status: StatusColors {
                info: Color::LightGreen,
                warning: Color::LightYellow,
            },
        }
    }

    #[test]
    fn applies_the_color_theme_to_the_screen_and_colored_elements() {
        let mut state = fixtures::glyph_disabled();
        update(&mut state, Action::ToggleInspectorProperties);
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;
        let buffer = render_to_buffer(&state, width, height, &color_theme);
        let unexpected_backgrounds = buffer
            .content
            .iter()
            .enumerate()
            .filter(|(_, cell)| ![color_theme.bg, color_theme.selection.bg].contains(&cell.bg))
            .take(10)
            .map(|(index, cell)| (index, cell.symbol().to_owned(), cell.bg))
            .collect::<Vec<_>>();
        assert!(
            buffer
                .content
                .iter()
                .all(|cell| [color_theme.bg, color_theme.selection.bg].contains(&cell.bg)),
            "unexpected backgrounds: {unexpected_backgrounds:?}"
        );
        assert_eq!(buffer.cell((2, 0)).unwrap().fg, color_theme.accent);
        assert_eq!(buffer.cell((1, 2)).unwrap().fg, color_theme.heading);
        assert_eq!(buffer.cell((3, 5)).unwrap().fg, color_theme.muted);
        assert_eq!(buffer.cell((60, 3)).unwrap().symbol(), "┃");
        assert_eq!(buffer.cell((60, 3)).unwrap().fg, color_theme.border);
        assert!(
            buffer
                .content
                .iter()
                .any(|cell| cell.symbol() == "G" && cell.fg == color_theme.status.warning)
        );
        assert!(
            buffer
                .content
                .iter()
                .any(|cell| cell.fg == color_theme.muted)
        );
        assert!(
            buffer
                .content
                .iter()
                .any(|cell| cell.fg == color_theme.muted)
        );
    }

    #[test]
    fn pane_dividers_leave_the_bottom_padding_empty() {
        let color_theme = test_color_theme();
        for (width, height) in [STANDARD_SIZE, WIDE_SIZE] {
            for state in [
                fixtures::startup(),
                fixtures::browse_planes(),
                fixtures::browse_ranges(),
                fixtures::browse_blocks(),
                fixtures::browse_code_points(),
                fixtures::search_name_results(),
                fixtures::search_empty(),
                fixtures::sequence(),
            ] {
                let buffer = render_to_buffer(&state, width, height, &color_theme);
                let divider_x = if state.browse().is_some_and(|browse| {
                    browse.level() == crate::browser::BrowseLevel::CodePointTable
                }) {
                    60
                } else {
                    width - 40
                };
                assert!(matches!(
                    buffer.cell((divider_x, height - 3)).unwrap().symbol(),
                    "│" | "┃"
                ));
                assert_eq!(buffer.cell((divider_x, height - 2)).unwrap().symbol(), " ");
            }
        }
    }

    #[test]
    fn search_divider_leaves_one_cell_at_the_right_edge() {
        let color_theme = test_color_theme();
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let buffer = render_to_buffer(&fixtures::search_empty(), width, height, &color_theme);
            let primary_width = if width >= 100 { width - 40 } else { width };
            for x in 0..primary_width - 1 {
                assert_eq!(buffer.cell((x, 3)).unwrap().symbol(), "─");
            }
            assert_eq!(buffer.cell((primary_width - 1, 3)).unwrap().symbol(), " ");
            if primary_width < width {
                assert_eq!(buffer.cell((primary_width, 3)).unwrap().symbol(), "│");
            }
        }
    }

    #[test]
    fn property_mode_heading_stays_fixed_when_scrolling_and_leaves_shell_labels_unchanged() {
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let mut state = fixtures::startup();
            let original = render_to_text(&state, width, height);
            for mode in ["Relevant", "All"] {
                let text = render_to_text(&state, width, height);
                let lines = text.lines().collect::<Vec<_>>();
                assert!(lines[2].contains("Properties"));
                assert!(lines[2].contains(mode));
                assert_eq!(lines[0], original.lines().next().unwrap());
                assert_eq!(lines.last().unwrap(), &original.lines().last().unwrap());

                let scrolled =
                    render_after_inspector_move(&state, width, height, InspectorMove::Last);
                assert_eq!(scrolled.lines().nth(2), Some(lines[2]));
                synchronize_inspector(&mut state, width, height);
                update(&mut state, Action::ToggleInspectorProperties);
            }
        }
    }

    #[test]
    fn inspector_selection_keeps_inner_padding_and_leaves_outer_padding_uncolored() {
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;
        let buffer = render_to_buffer(&fixtures::startup(), width, height, &color_theme);

        for x in 1..58 {
            let cell = buffer.cell((x, 4)).unwrap();
            assert_eq!(cell.bg, color_theme.selection.bg);
        }
        assert_eq!(buffer.cell((1, 4)).unwrap().fg, color_theme.selection.fg);
        assert_eq!(buffer.cell((1, 4)).unwrap().symbol(), " ");
        assert_eq!(buffer.cell((2, 4)).unwrap().symbol(), "C");
        assert_eq!(buffer.cell((57, 4)).unwrap().symbol(), " ");
        assert_eq!(buffer.cell((1, 5)).unwrap().symbol(), " ");
        assert_eq!(buffer.cell((2, 5)).unwrap().symbol(), "C");
        assert_eq!(buffer.cell((0, 4)).unwrap().bg, color_theme.bg);
        assert_eq!(buffer.cell((58, 4)).unwrap().bg, color_theme.bg);

        let mut state = fixtures::startup();
        synchronize_inspector(&mut state, width, height);
        update(&mut state, Action::MoveInspector(InspectorMove::NextField));
        let moved = render_to_buffer(&state, width, height, &color_theme);
        assert_eq!(moved.cell((1, 4)).unwrap().bg, color_theme.bg);
        assert_eq!(moved.cell((1, 5)).unwrap().bg, color_theme.selection.bg);
    }

    #[test]
    fn returning_to_the_first_property_restores_the_identity_heading() {
        let (width, height) = MINIMUM_SIZE;

        for movement in [InspectorMove::PreviousField, InspectorMove::PageBackward] {
            let mut state = fixtures::details_canonical_decomposition();
            synchronize_inspector(&mut state, width, height);
            update(&mut state, Action::MoveInspector(InspectorMove::Last));
            while state.inspector().selected_index() > 0 {
                update(&mut state, Action::MoveInspector(movement));
            }

            let rendered = render_to_text(&state, width, height);
            assert!(
                rendered
                    .lines()
                    .take(4)
                    .any(|line| line.contains("Identity")),
                "{movement:?}"
            );
        }
    }

    #[test]
    fn footer_status_replaces_short_help_with_the_requested_severity_color() {
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;
        let mut state = fixtures::startup();

        for (status, expected_message, expected_color) in [
            (
                crate::app::FooterStatus::info("Copied Code Point"),
                "Copied Code Point",
                color_theme.status.info,
            ),
            (
                crate::app::FooterStatus::warning("No value to copy: Aliases"),
                "No value to copy: Aliases",
                color_theme.status.warning,
            ),
        ] {
            update(&mut state, Action::ShowFooterStatus(status));
            let buffer = render_to_buffer(&state, width, height, &color_theme);
            let footer = (0..width)
                .filter_map(|x| buffer.cell((x, height - 1)))
                .map(|cell| cell.symbol())
                .collect::<String>();

            assert_eq!(footer.trim(), expected_message);
            assert_eq!(buffer.cell((1, height - 1)).unwrap().fg, expected_color);
        }
    }

    #[test]
    fn list_selection_keeps_inner_padding_and_leaves_outer_padding_uncolored() {
        let color_theme = test_color_theme();
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let right = if width >= 100 { width - 42 } else { width - 2 };
            for (state, selected_y) in [
                (fixtures::search_name_results(), 5),
                (fixtures::browse_planes(), 3),
                (fixtures::browse_ranges(), 3),
                (fixtures::browse_blocks(), 3),
                (fixtures::browse_block_filter_applied("latin"), 3),
                (fixtures::bookmark_filter_applied("latin"), 3),
            ] {
                let buffer = render_to_buffer(&state, width, height, &color_theme);
                for x in 2..right {
                    let cell = buffer.cell((x, selected_y)).unwrap();
                    assert_eq!(cell.bg, color_theme.selection.bg);
                }
                assert_eq!(buffer.cell((2, selected_y)).unwrap().symbol(), " ");
                assert_eq!(buffer.cell((right - 1, selected_y)).unwrap().symbol(), " ");
                assert_ne!(buffer.cell((3, selected_y)).unwrap().symbol(), " ");
                assert_eq!(buffer.cell((2, selected_y + 1)).unwrap().symbol(), " ");
                assert_eq!(
                    buffer.cell((2, selected_y)).unwrap().fg,
                    color_theme.selection.fg
                );
                assert_eq!(buffer.cell((1, selected_y)).unwrap().bg, color_theme.bg);
                assert_eq!(buffer.cell((right, selected_y)).unwrap().bg, color_theme.bg);
            }
        }
    }

    #[test]
    fn matches_remain_visible_on_selected_and_unselected_rows() {
        let color_theme = test_color_theme();
        for (width, height) in [MINIMUM_SIZE, STANDARD_SIZE, WIDE_SIZE] {
            let list_width = crate::ui::layout::search(Rect::new(0, 0, width, height))
                .results
                .width;
            for (state, expected, first_row, has_selection) in [
                (fixtures::search_name_results(), "RIGHTWARDS ARROW", 5, true),
                (
                    fixtures::browse_block_filter(" \tLaTiN \t"),
                    "Latin",
                    5,
                    false,
                ),
                (
                    fixtures::browse_block_filter_applied(" \tLaTiN \t"),
                    "Latin",
                    3,
                    true,
                ),
                (fixtures::bookmark_filter(" \tLaTiN \t"), "LATIN", 5, false),
                (
                    fixtures::bookmark_filter_applied(" \tLaTiN \t"),
                    "LATIN",
                    3,
                    true,
                ),
                (fixtures::bookmark_filter("u+004"), "U+004", 5, false),
                (fixtures::bookmark_filter_applied("u+004"), "U+004", 3, true),
            ] {
                let buffer = render_to_buffer(&state, width, height, &color_theme);
                for (row, selected) in [(first_row, has_selection), (first_row + 1, false)] {
                    let (fg, bg) = if selected {
                        (color_theme.selection.fg, color_theme.selection.bg)
                    } else {
                        (color_theme.r#match, color_theme.bg)
                    };
                    let highlighted = (0..list_width)
                        .map(|column| buffer.cell((column, row)).unwrap())
                        .filter(|cell| cell.modifier.contains(Modifier::BOLD))
                        .map(|cell| {
                            assert_eq!(cell.fg, fg);
                            assert_eq!(cell.bg, bg);
                            cell.symbol()
                        })
                        .collect::<String>();
                    assert_eq!(highlighted, expected, "{width}x{height}, row {row}");
                }
            }
        }
    }

    #[test]
    fn search_empty_states_use_dedicated_message_and_preview_colors() {
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;

        let empty = render_to_buffer(&fixtures::search_empty(), width, height, &color_theme);
        assert!(
            empty
                .cell((2, 5))
                .unwrap()
                .modifier
                .contains(Modifier::BOLD)
        );
        assert_eq!(empty.cell((2, 6)).unwrap().fg, color_theme.heading);
        assert_eq!(empty.cell((12, 6)).unwrap().fg, color_theme.muted);
        assert!(
            empty
                .content
                .iter()
                .any(|cell| { cell.symbol() == "N" && cell.fg == color_theme.muted })
        );

        let no_results =
            render_to_buffer(&fixtures::search_no_results(), width, height, &color_theme);
        assert!(
            no_results
                .cell((2, 5))
                .unwrap()
                .modifier
                .contains(Modifier::BOLD)
        );
        assert_eq!(no_results.cell((2, 6)).unwrap().fg, color_theme.muted);
    }

    #[test]
    fn list_scrollbar_does_not_follow_a_cursor_moving_within_the_viewport() {
        let color_theme = ColorTheme::default();
        let (width, height) = STANDARD_SIZE;
        let mut state = fixtures::browse_ranges();
        update(
            &mut state,
            Action::ResizeBrowserViewport(browser_list_height(Rect::new(0, 0, width, height))),
        );
        let before = render_to_buffer(&state, width, height, &color_theme);

        update(&mut state, Action::MoveBrowser(BrowseMove::Down));
        let after = render_to_buffer(&state, width, height, &color_theme);

        let scrollbar_before = (1..28)
            .map(|y| before.cell((58, y)).unwrap().symbol())
            .collect::<String>();
        let scrollbar_after = (1..28)
            .map(|y| after.cell((58, y)).unwrap().symbol())
            .collect::<String>();
        assert_eq!(scrollbar_after, scrollbar_before);
    }

    #[test]
    fn code_point_selection_uses_the_global_selection_fg_and_bg() {
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;
        let state = fixtures::browse_code_points();
        let buffer = render_to_buffer(&state, width, height, &color_theme);
        let selected_cells = buffer
            .content
            .iter()
            .filter(|cell| cell.bg == color_theme.selection.bg)
            .collect::<Vec<_>>();

        assert_eq!(selected_cells.len(), 3);
        assert!(
            selected_cells
                .iter()
                .all(|cell| cell.fg == color_theme.selection.fg)
        );
        assert_eq!(
            selected_cells
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>(),
            " A "
        );
    }

    #[test]
    fn code_point_table_axes_highlight_only_the_selected_row_and_column() {
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;
        let buffer = render_to_buffer(&fixtures::browse_code_points(), width, height, &color_theme);

        assert_eq!(buffer.cell((10, 3)).unwrap().fg, color_theme.muted);
        assert_eq!(buffer.cell((13, 3)).unwrap().fg, color_theme.accent);
        assert_eq!(buffer.cell((2, 4)).unwrap().fg, color_theme.muted);
        assert_eq!(buffer.cell((2, 8)).unwrap().fg, color_theme.accent);
        assert!(
            buffer
                .cell((13, 3))
                .unwrap()
                .modifier
                .contains(Modifier::BOLD)
        );
        assert!(
            buffer
                .cell((2, 8))
                .unwrap()
                .modifier
                .contains(Modifier::BOLD)
        );
        assert_eq!(buffer.cell((13, 8)).unwrap().bg, color_theme.selection.bg);
    }

    #[test]
    fn search_and_browse_detail_keys_use_the_key_value_label_color() {
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;

        for state in [fixtures::search_name_results(), fixtures::browse_planes()] {
            let buffer = render_to_buffer(&state, width, height, &color_theme);

            assert_eq!(buffer.cell((63, 3)).unwrap().fg, color_theme.muted);
        }
    }

    #[test]
    fn help_uses_dedicated_link_and_key_colors() {
        let color_theme = test_color_theme();
        let (width, height) = STANDARD_SIZE;
        let mut state = fixtures::startup();
        update(&mut state, Action::ToggleHelp);
        let buffer = render_to_buffer(&state, width, height, &color_theme);

        assert_eq!(buffer.cell((2, 7)).unwrap().symbol(), "h");
        assert_eq!(buffer.cell((2, 7)).unwrap().fg, color_theme.link);
        assert_eq!(buffer.cell((1, 8)).unwrap().symbol(), " ");
        assert_eq!(buffer.cell((2, 10)).unwrap().symbol(), "h");
        assert_eq!(buffer.cell((2, 10)).unwrap().fg, color_theme.key);
        assert_eq!(buffer.cell((5, 10)).unwrap().symbol(), "L");
        assert_eq!(buffer.cell((5, 10)).unwrap().fg, color_theme.key);
        assert_eq!(buffer.cell((1, height - 1)).unwrap().fg, color_theme.key);
        assert_eq!(buffer.cell((5, height - 1)).unwrap().fg, color_theme.muted);
    }

    #[test]
    fn startup_standard() {
        let state = fixtures::glyph_basic();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn startup_minimum() {
        let state = fixtures::startup();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn sequence_standard() {
        let state = fixtures::sequence();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn sequence_minimum() {
        let state = fixtures::sequence();
        let (width, height) = MINIMUM_SIZE;

        let screen = render_to_text(&state, width, height);
        assert!(screen.contains("Y Copy..."));
        insta::assert_snapshot!(screen);
    }

    #[test]
    fn normalization_standard() {
        let mut state = AppState::with_sequence("A\u{0301} ①👩‍💻".to_owned());
        update(&mut state, Action::OpenNormalization);
        update(
            &mut state,
            Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
        );
        update(
            &mut state,
            Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
        );
        insta::assert_snapshot!(render_to_text(&state, STANDARD_SIZE.0, STANDARD_SIZE.1));
    }

    #[test]
    fn normalization_minimum() {
        let mut state = AppState::with_sequence("A\u{0301} ①👩‍💻".to_owned());
        update(&mut state, Action::OpenNormalization);
        insta::assert_snapshot!(render_to_text(&state, MINIMUM_SIZE.0, MINIMUM_SIZE.1));
    }

    #[test]
    fn normalization_long_minimum() {
        let mut state = AppState::with_sequence(format!(
            "{}A\u{0301} ①{}",
            "ASCII ".repeat(100),
            " tail".repeat(100)
        ));
        update(&mut state, Action::OpenNormalization);
        insta::assert_snapshot!(render_to_text(&state, MINIMUM_SIZE.0, MINIMUM_SIZE.1));
    }

    #[test]
    fn normalization_unchanged_controls_minimum() {
        let mut state = AppState::with_sequence("é\t\r\n\u{1b}\u{202e}\u{fe0f}".to_owned());
        update(&mut state, Action::OpenNormalization);
        insta::assert_snapshot!(render_to_text(&state, MINIMUM_SIZE.0, MINIMUM_SIZE.1));
    }

    #[test]
    fn normalization_keeps_the_selection_and_difference_colors_separate() {
        let mut state = AppState::with_sequence("A\u{0301} ①👩‍💻".to_owned());
        update(&mut state, Action::OpenNormalization);
        let theme = test_color_theme();
        let buffer = render_to_buffer(&state, 60, 16, &theme);
        for (x, y) in [(2, 3), (2, 4), (2, 13), (2, 14)] {
            let cell = buffer.cell((x, y)).unwrap();
            assert_eq!(cell.bg, theme.difference.bg);
            assert_eq!(cell.fg, theme.difference.fg);
            assert!(cell.modifier.contains(Modifier::UNDERLINED));
        }
        for x in 1..58 {
            assert_eq!(buffer.cell((x, 7)).unwrap().bg, theme.selection.bg);
        }
        assert_eq!(buffer.cell((1, 7)).unwrap().symbol(), " ");
        assert_eq!(buffer.cell((57, 7)).unwrap().symbol(), " ");
        assert_eq!(buffer.cell((16, 4)).unwrap().bg, theme.bg);
    }

    fn nfkc_result(source: &str) -> AppState {
        let mut state = AppState::with_sequence(source.to_owned());
        update(&mut state, Action::OpenNormalization);
        for _ in 0..2 {
            update(
                &mut state,
                Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
            );
        }
        update(&mut state, Action::InspectNormalizationResult);
        state
    }

    #[test]
    fn normalization_result_standard() {
        let mut state = nfkc_result("A\u{0301} ﬃ①👩‍💻");
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Next),
        );
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Next),
        );
        insta::assert_snapshot!(render_to_text(&state, 100, 30));
    }

    #[test]
    fn normalization_result_minimum() {
        let state = nfkc_result("ﬃ①");
        insta::assert_snapshot!(render_to_text(&state, 60, 16));
    }

    #[test]
    fn normalization_result_decomposed_minimum() {
        let mut state = AppState::with_sequence("éé".to_owned());
        update(&mut state, Action::OpenNormalization);
        update(
            &mut state,
            Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
        );
        update(&mut state, Action::InspectNormalizationResult);
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Next),
        );
        insta::assert_snapshot!(render_to_text(&state, 60, 16));
    }

    #[test]
    fn original_reference_marks_only_the_range_corresponding_to_the_result_selection() {
        let mut state = nfkc_result("ﬃ①");
        let theme = test_color_theme();
        for index in 0..4 {
            let buffer = render_to_buffer(&state, 60, 16, &theme);
            let original_y = if index < 3 { 3 } else { 4 };
            assert_eq!(
                buffer.cell((6, original_y)).unwrap().bg,
                theme.inactive_selection.bg
            );
            assert_eq!(
                buffer.cell((6, original_y)).unwrap().fg,
                theme.inactive_selection.fg
            );
            assert_eq!(buffer[(2, original_y)].fg, theme.muted);
            assert!(buffer[(2, original_y)].modifier.contains(Modifier::BOLD));
            assert_eq!(buffer[(30, index + 3)].bg, theme.selection.bg);
            assert_eq!(
                buffer
                    .cell((6, if original_y == 3 { 4 } else { 3 }))
                    .unwrap()
                    .bg,
                theme.bg
            );
            let text = (2..22)
                .map(|x| buffer.cell((x, original_y)).unwrap().symbol())
                .collect::<String>();
            assert!(text.contains(if index < 3 { "U+FB03" } else { "U+2460" }));
            update(
                &mut state,
                Action::MoveSequence(crate::sequence::SequenceMove::Next),
            );
        }
    }

    #[test]
    fn sequence_wide() {
        let state = fixtures::sequence();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn sequence_scrolled_minimum() {
        let mut state = AppState::with_sequence(format!("A{}B", "\u{0301}".repeat(14)));
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Last),
        );
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Previous),
        );
        let (width, height) = MINIMUM_SIZE;
        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn sequence_selected_combining_standard() {
        let mut state = fixtures::sequence();
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Next),
        );
        let (width, height) = STANDARD_SIZE;
        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn sequence_wrapped_coordinate_standard() {
        let mut state =
            AppState::with_sequence(format!("{}A{}", "X".repeat(10), "\u{0301}".repeat(11)));
        update(
            &mut state,
            Action::MoveSequence(crate::sequence::SequenceMove::Last),
        );
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn glyph_wide() {
        let state = fixtures::glyph_wide();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn glyph_combining_standard() {
        let state = fixtures::glyph_combining();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn glyph_missing_standard() {
        let state = fixtures::glyph_missing();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn inspector_minimum_width_wraps_values_in_the_value_column() {
        let state = fixtures::inspector_plane_16_end();

        insta::assert_snapshot!(render_to_text(&state, MINIMUM_SIZE.0, MINIMUM_SIZE.1 + 1));
    }

    #[test]
    fn terminal_too_small() {
        let state = fixtures::startup();

        insta::assert_snapshot!(render_to_text(&state, 59, 15));
    }

    #[test]
    fn details_aliases_standard() {
        let state = fixtures::details_aliases();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn details_canonical_decomposition_standard_at_normalization() {
        let state = fixtures::details_canonical_decomposition();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_after_inspector_move(
            &state,
            width,
            height,
            InspectorMove::Last,
        ));
    }

    #[test]
    fn details_compatibility_decomposition_wide() {
        let state = fixtures::details_compatibility_decomposition();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn details_canonical_decomposition_minimum_at_middle() {
        let state = fixtures::details_canonical_decomposition();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_after_inspector_move(
            &state,
            width,
            height,
            InspectorMove::PageForward,
        ));
    }

    #[test]
    fn details_canonical_decomposition_minimum_at_end() {
        let state = fixtures::details_scrolled_minimum();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_planes_standard() {
        let state = fixtures::browse_planes();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_planes_minimum_at_last_plane() {
        let state = fixtures::browse_planes_last();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_planes_wide_at_middle_plane() {
        let state = fixtures::browse_planes_middle();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_ranges_standard() {
        let state = fixtures::browse_ranges();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_ranges_minimum_at_middle_range() {
        let state = fixtures::browse_ranges_middle();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_ranges_wide_at_last_range() {
        let state = fixtures::browse_ranges_last();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_ranges_minimum_after_reversing_at_the_bottom_edge() {
        let state = fixtures::browse_ranges_after_reverse();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_blocks_standard() {
        let state = fixtures::browse_blocks();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_blocks_from_gap_minimum() {
        let state = fixtures::browse_blocks_from_gap();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_block_code_points_short_minimum() {
        let state = fixtures::browse_block_code_points_short();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_block_code_points_long_end_wide() {
        let state = fixtures::browse_block_code_points_long_end();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_code_points_standard() {
        let state = fixtures::browse_code_points();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_code_points_minimum_at_last_row() {
        let state = fixtures::browse_code_points_minimum();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_code_points_special_values() {
        let state = fixtures::browse_special();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn browse_code_points_wide_at_plane_16_end() {
        let state = fixtures::browse_plane_16_end();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_empty_standard() {
        let state = fixtures::search_empty();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_name_results_standard() {
        let state = fixtures::search_name_results();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_alias_results_standard() {
        let state = fixtures::search_alias_results();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_alias_results_wide() {
        let state = fixtures::search_alias_results();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_name_results_minimum_with_scrolled_viewport() {
        let state = fixtures::search_name_results_minimum();
        let (width, height) = MINIMUM_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_combined_results_standard() {
        let state = fixtures::search_combined_results();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_no_results_standard() {
        let state = fixtures::search_no_results();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_invalid_notation_standard() {
        let state = fixtures::search_invalid_notation();
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn search_special_wide() {
        let state = fixtures::search_special();
        let (width, height) = WIDE_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn inspector_help_standard() {
        let mut state = fixtures::startup();
        update(&mut state, Action::ToggleHelp);
        let (width, height) = STANDARD_SIZE;

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn inspector_help_minimum_scrolled_to_end() {
        let mut state = fixtures::startup();
        let (width, height) = MINIMUM_SIZE;
        let keymap = ResolvedKeymap::default();
        update(&mut state, Action::ToggleHelp);
        synchronize_help(&mut state, width, height, &keymap);
        update(&mut state, Action::MoveHelp(crate::help::HelpMove::Last));

        insta::assert_snapshot!(render_to_text(&state, width, height));
    }

    #[test]
    fn help_hides_the_glyph_preview_request() {
        let mut state = fixtures::glyph_basic();
        update(&mut state, Action::ToggleHelp);

        assert_eq!(
            crate::ui::glyph_preview_request(
                Rect::new(0, 0, 100, 30),
                &state,
                &UiSettings::default()
            ),
            None
        );
    }

    #[test]
    fn text_inputs_place_the_terminal_cursor_after_the_query() {
        for (state, position) in [
            (fixtures::search_name_results(), (25, 2)),
            (fixtures::browse_block_filter("latin"), (14, 2)),
            (fixtures::bookmark_filter("latin"), (14, 2)),
        ] {
            let (width, height) = STANDARD_SIZE;
            let backend = TestBackend::new(width, height);
            let mut terminal = Terminal::new(backend).unwrap();

            terminal
                .draw(|frame| {
                    render(
                        frame,
                        &state,
                        &ColorTheme::default(),
                        &UiSettings::default(),
                        &ResolvedKeymap::default(),
                    )
                })
                .unwrap();

            terminal.backend_mut().assert_cursor_position(position);
        }
    }

    #[test]
    fn text_input_cursor_hides_the_terminal_cursor_in_input_views_and_help() {
        for mut state in [
            fixtures::search_name_results(),
            fixtures::browse_block_filter("latin"),
            fixtures::bookmark_filter("latin"),
        ] {
            let (width, height) = STANDARD_SIZE;
            let backend = TestBackend::new(width, height);
            let mut terminal = Terminal::new(backend).unwrap();
            let ui = UiSettings {
                input_cursor: crate::ui::settings::InputCursor::Text("|".to_owned()),
                ..UiSettings::default()
            };

            terminal
                .draw(|frame| {
                    render(
                        frame,
                        &state,
                        &ColorTheme::default(),
                        &ui,
                        &ResolvedKeymap::default(),
                    )
                })
                .unwrap();
            assert!(!terminal.backend().cursor_visible());

            update(&mut state, Action::ToggleHelp);
            terminal
                .draw(|frame| {
                    render(
                        frame,
                        &state,
                        &ColorTheme::default(),
                        &ui,
                        &ResolvedKeymap::default(),
                    )
                })
                .unwrap();
            assert!(!terminal.backend().cursor_visible());
        }
    }
}
