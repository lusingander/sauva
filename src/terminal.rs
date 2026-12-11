use std::io;

use ratatui::{
    DefaultTerminal,
    backend::Backend,
    crossterm::{
        SynchronizedUpdate,
        event::{self, Event},
        terminal::window_size,
    },
    layout::Rect,
};

use crate::{
    app::{Action, AppState, FooterStatus, View, update},
    bookmarks,
    browser::BrowseLevel,
    clipboard::{ClipboardWriter, SystemClipboard},
    glyph::{
        runtime::{GlyphPreviewRuntime, TerminalPixelMetrics},
        settings::GlyphPreviewSettings,
    },
    graphics::{self, GraphicsMode},
    image::kitty,
    input::action_for_key,
    keybindings::ResolvedKeymap,
    ui::{
        self, inspector,
        layout::{
            bookmarks_list_height, browser_list_height, search_result_height, sequence_list_height,
        },
        normalization_result, render,
        settings::UiSettings,
        theme::ColorTheme,
    },
};

pub fn run(
    state: &mut AppState,
    graphics_mode: GraphicsMode,
    glyph_preview: &GlyphPreviewSettings,
    color_theme: &ColorTheme,
    ui: &UiSettings,
    keymap: &ResolvedKeymap,
) -> io::Result<()> {
    let availability = graphics::detect(graphics_mode);
    let mut preview_runtime =
        GlyphPreviewRuntime::with_settings(availability, glyph_preview.clone());
    let mut clipboard = SystemClipboard::default();
    update(
        state,
        Action::UpdateGlyphPreview(preview_runtime.configure_update()),
    );
    let _color_output = preview_runtime
        .uses_kitty_placeholders()
        .then(kitty::enable_placeholder_colors);

    ratatui::run(|terminal| {
        let run_result = run_event_loop(
            terminal,
            state,
            &mut preview_runtime,
            &mut clipboard,
            color_theme,
            ui,
            keymap,
        );
        let preview_cleanup_result = preview_runtime.cleanup(terminal.backend_mut());

        run_result.and(preview_cleanup_result)
    })
}

fn run_event_loop(
    terminal: &mut DefaultTerminal,
    state: &mut AppState,
    preview_runtime: &mut GlyphPreviewRuntime,
    clipboard: &mut impl ClipboardWriter,
    color_theme: &ColorTheme,
    ui: &UiSettings,
    keymap: &ResolvedKeymap,
) -> io::Result<()> {
    let mut needs_clear = false;
    while state.is_running() {
        let size = terminal.size()?;
        let area = Rect::new(0, 0, size.width, size.height);
        let preview_request = ui::glyph_preview_request(area, state, ui);
        let preview_code_point = preview_request
            .map(|request| request.code_point)
            .unwrap_or_else(|| state.selected());
        let preview_placeholder = preview_request.map(|request| request.placeholder);
        let terminal_pixels = window_size().ok().map(|size| TerminalPixelMetrics {
            columns: size.columns,
            rows: size.rows,
            width: size.width,
            height: size.height,
        });
        // Use a separate stdout handle so the closure can borrow the whole terminal.
        io::stdout().sync_update(|_| -> io::Result<()> {
            if needs_clear {
                // Some terminals retain parts of combining-character sequences after a differential redraw.
                // Clear at screen boundaries so the next screen starts from empty cells without clearing during ordinary navigation.
                // A full redraw does not need Terminal::clear's cursor-position query.
                terminal.backend_mut().clear()?;
                // The last draw left the current buffer empty; discard the previous frame.
                terminal.swap_buffers();
            }
            let preview_update = preview_runtime.synchronize(
                terminal.backend_mut(),
                preview_code_point,
                preview_placeholder,
                terminal_pixels,
            );
            update(state, Action::UpdateGlyphPreview(preview_update));
            resize_active_view(state, area, keymap);
            terminal
                .draw(|frame| {
                    render::render(frame, state, color_theme, ui, keymap);
                    preview_runtime.render_image(frame.buffer_mut());
                })
                .map(|_| ())
        })??;
        needs_clear = false;

        if let Event::Key(key) = event::read()?
            && let Some(action) = action_for_key(state, key, keymap)
        {
            let previous_screen = VisibleScreen::for_state(state);
            update(state, action);
            handle_clipboard_request(state, clipboard);
            handle_reference_request(state, |url| open::that_detached(url));
            handle_bookmark_request(state);
            needs_clear = previous_screen != VisibleScreen::for_state(state);
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VisibleScreen {
    Help,
    CopyDialog,
    MappingDialog,
    Property,
    Inspector,
    Browser(BrowseLevel),
    Search,
    Bookmarks,
    Sequence,
    Normalization,
    NormalizationResult,
}

impl VisibleScreen {
    fn for_state(state: &AppState) -> Self {
        if state.help().is_open() {
            return Self::Help;
        }
        if state.copy_dialog().is_some() {
            return Self::CopyDialog;
        }
        if state.mapping_dialog().is_some() {
            return Self::MappingDialog;
        }
        if state.property().is_some() {
            return Self::Property;
        }

        match state.view() {
            View::Inspector => Self::Inspector,
            View::Browser => Self::Browser(
                state
                    .browse()
                    .expect("the browser view always has browse state")
                    .level(),
            ),
            View::Search => Self::Search,
            View::Bookmarks => Self::Bookmarks,
            View::Sequence if state.showing_normalization_result() => Self::NormalizationResult,
            View::Sequence => Self::Sequence,
            View::Normalization => Self::Normalization,
        }
    }
}

fn handle_clipboard_request(state: &mut AppState, clipboard: &mut impl ClipboardWriter) {
    let Some(request) = state.take_clipboard_request() else {
        return;
    };
    let status = match request.value() {
        None => FooterStatus::warning(format!("No value to copy: {}", request.label())),
        Some(value) => match clipboard.write_text(value) {
            Ok(()) => FooterStatus::info(request.success_message()),
            Err(error) => FooterStatus::warning(error.to_string()),
        },
    };
    let action = if request.is_from_copy_dialog() {
        Action::CompleteCopyDialog(status)
    } else {
        Action::ShowFooterStatus(status)
    };
    update(state, action);
}

fn handle_reference_request(
    state: &mut AppState,
    open_reference: impl FnOnce(&str) -> io::Result<()>,
) {
    let Some(url) = state.take_reference_request() else {
        return;
    };
    let status = match open_reference(url) {
        Ok(()) => FooterStatus::info("Opened reference in browser"),
        Err(error) => FooterStatus::warning(format!("Could not open reference: {error}")),
    };
    update(state, Action::ShowFooterStatus(status));
}

fn handle_bookmark_request(state: &mut AppState) {
    let Some(request) = state.take_bookmark_request() else {
        return;
    };
    let action = match bookmarks::set_bookmarked(request.code_point, request.bookmarked) {
        Ok(entries) => Action::CompleteBookmark { entries, request },
        Err(error) => Action::ShowFooterStatus(FooterStatus::warning(error.to_string())),
    };
    update(state, action);
}

fn resize_active_view(state: &mut AppState, area: Rect, keymap: &ResolvedKeymap) {
    if state.help().is_open() {
        let metrics = crate::ui::help::viewport_metrics(area, state, keymap);
        update(
            state,
            Action::ResizeHelpViewport {
                viewport_height: metrics.viewport_height,
                document_height: metrics.document_height,
            },
        );
        return;
    }
    if state.copy_dialog().is_some() {
        return;
    }
    if let Some(dialog) = state.mapping_dialog() {
        let height = crate::ui::mapping_dialog::viewport_height(area, dialog.code_points().len());
        update(state, Action::ResizeMappingDialogViewport(height));
        return;
    }
    if state.property().is_some() {
        let (viewport_height, document_height) = crate::ui::property::viewport_metrics(area, state);
        update(
            state,
            Action::ResizePropertyViewport {
                viewport_height,
                document_height,
            },
        );
        return;
    }

    let action = match state.view() {
        View::Inspector => {
            let metrics = inspector::viewport_metrics(area, state);
            Action::ResizeInspectorViewport {
                viewport_height: metrics.viewport_height,
                document_height: metrics.document_height,
                field_ranges: metrics.field_ranges,
                groups: metrics.groups,
            }
        }
        View::Browser => Action::ResizeBrowserViewport(browser_list_height(area)),
        View::Search => Action::ResizeSearchViewport(search_result_height(area)),
        View::Bookmarks => Action::ResizeBookmarksViewport(bookmarks_list_height(area)),
        View::Sequence if state.showing_normalization_result() => {
            let (original, result) = normalization_result::viewport_heights(area, state);
            update(state, Action::ResizeNormalizationOriginalViewport(original));
            Action::ResizeSequenceViewport(result)
        }
        View::Sequence => Action::ResizeSequenceViewport(sequence_list_height(area)),
        View::Normalization => return,
    };
    update(state, action);
}

#[cfg(test)]
mod tests {
    #[test]
    fn property_reference_actions_preserve_the_page_and_report_browser_failures() {
        use crate::viewport::DocumentMove;
        let mut state = crate::app::AppState::default();
        crate::app::update(&mut state, crate::app::Action::OpenProperty);
        crate::app::update(
            &mut state,
            crate::app::Action::ResizePropertyViewport {
                viewport_height: 3,
                document_height: 100,
            },
        );
        crate::app::update(
            &mut state,
            crate::app::Action::MoveProperty(DocumentMove::Last),
        );
        let property = state.property().unwrap().clone();
        crate::app::update(&mut state, crate::app::Action::CopyPropertyReference);
        let mut clipboard = TestClipboard::succeeding();
        super::handle_clipboard_request(&mut state, &mut clipboard);
        assert_eq!(clipboard.writes, [property.reference().url]);
        assert_eq!(state.property(), Some(&property));
        for failed in [false, true] {
            crate::app::update(&mut state, crate::app::Action::OpenPropertyReference);
            super::handle_reference_request(&mut state, |url| {
                assert_eq!(url, property.reference().url);
                if failed {
                    Err(std::io::Error::other("no browser"))
                } else {
                    Ok(())
                }
            });
            assert_eq!(state.property(), Some(&property));
            assert!(state.take_reference_request().is_none());
            let status = state.footer_status().unwrap();
            assert_eq!(
                status.level(),
                if failed {
                    crate::app::FooterStatusLevel::Warning
                } else {
                    crate::app::FooterStatusLevel::Info
                }
            );
            assert!(status.message().contains(if failed {
                "no browser"
            } else {
                "Opened reference"
            }));
        }
    }

    use super::*;
    use crate::{
        app::FooterStatusLevel,
        browser::{BrowseLevel, BrowseMove},
        clipboard::ClipboardError,
        fixtures,
        inspector::InspectorMove,
        normalization::NormalizationMove,
        sequence::SequenceMove,
    };

    fn transition_requires_clear(state: &mut AppState, action: Action) -> bool {
        let previous_screen = VisibleScreen::for_state(state);
        update(state, action);
        previous_screen != VisibleScreen::for_state(state)
    }

    struct TestClipboard {
        result: Result<(), ClipboardError>,
        writes: Vec<String>,
    }

    impl TestClipboard {
        fn succeeding() -> Self {
            Self {
                result: Ok(()),
                writes: Vec::new(),
            }
        }

        fn failing(error: ClipboardError) -> Self {
            Self {
                result: Err(error),
                writes: Vec::new(),
            }
        }
    }

    impl ClipboardWriter for TestClipboard {
        fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
            self.writes.push(text.to_owned());
            self.result
        }
    }

    #[test]
    fn clears_when_the_visible_screen_changes() {
        let mut state = fixtures::startup();

        assert!(transition_requires_clear(&mut state, Action::ToggleHelp));
        assert!(transition_requires_clear(&mut state, Action::ToggleHelp));
        assert!(transition_requires_clear(&mut state, Action::OpenSearch));
        assert!(transition_requires_clear(&mut state, Action::CloseSearch));
        assert!(transition_requires_clear(
            &mut state,
            Action::OpenBrowser(BrowseLevel::Plane),
        ));
        assert!(transition_requires_clear(
            &mut state,
            Action::AdvanceBrowser,
        ));
        assert!(transition_requires_clear(&mut state, Action::BackBrowser));
        assert!(transition_requires_clear(&mut state, Action::CloseBrowser));

        let mut sequence = AppState::with_sequence("A\u{0301}".to_owned());
        assert!(transition_requires_clear(
            &mut sequence,
            Action::InspectSequenceCodePoint,
        ));
        assert!(transition_requires_clear(
            &mut sequence,
            Action::BackInspector,
        ));
    }

    #[test]
    fn does_not_clear_for_updates_within_the_visible_screen() {
        let mut state = fixtures::startup();

        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveInspector(InspectorMove::NextField),
        ));
        assert!(transition_requires_clear(
            &mut state,
            Action::OpenBrowser(BrowseLevel::CodePointTable),
        ));
        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveBrowser(BrowseMove::Right),
        ));
    }

    #[test]
    fn clears_at_normalization_comparison_result_and_inspector_boundaries() {
        let mut state = AppState::with_sequence("A\u{0301}①".to_owned());
        assert_eq!(VisibleScreen::for_state(&state), VisibleScreen::Sequence);
        assert!(transition_requires_clear(
            &mut state,
            Action::OpenNormalization
        ));
        assert_eq!(
            VisibleScreen::for_state(&state),
            VisibleScreen::Normalization
        );
        assert!(transition_requires_clear(
            &mut state,
            Action::InspectNormalizationResult
        ));
        assert_eq!(
            VisibleScreen::for_state(&state),
            VisibleScreen::NormalizationResult
        );
        assert!(transition_requires_clear(
            &mut state,
            Action::InspectSequenceCodePoint
        ));
        assert!(transition_requires_clear(&mut state, Action::BackInspector));
        assert_eq!(
            VisibleScreen::for_state(&state),
            VisibleScreen::NormalizationResult
        );
        assert!(transition_requires_clear(
            &mut state,
            Action::ReturnToNormalization
        ));
        assert!(transition_requires_clear(
            &mut state,
            Action::CloseNormalization
        ));
        assert_eq!(VisibleScreen::for_state(&state), VisibleScreen::Sequence);
    }

    #[test]
    fn normalization_navigation_does_not_clear_but_contextual_help_does() {
        let mut state = AppState::with_sequence("A\u{0301}①".to_owned());
        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveSequence(SequenceMove::Next)
        ));
        update(&mut state, Action::OpenNormalization);
        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveNormalization(NormalizationMove::Next)
        ));
        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveNormalization(NormalizationMove::Next)
        ));
        assert!(transition_requires_clear(&mut state, Action::ToggleHelp));
        assert_eq!(VisibleScreen::for_state(&state), VisibleScreen::Help);
        assert!(transition_requires_clear(&mut state, Action::CloseHelp));
        assert_eq!(
            VisibleScreen::for_state(&state),
            VisibleScreen::Normalization
        );
        update(&mut state, Action::InspectNormalizationResult);
        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveSequence(SequenceMove::Next)
        ));
        assert!(transition_requires_clear(&mut state, Action::ToggleHelp));
        assert!(transition_requires_clear(&mut state, Action::CloseHelp));
        assert_eq!(
            VisibleScreen::for_state(&state),
            VisibleScreen::NormalizationResult
        );
    }

    #[test]
    fn mapping_dialog_clears_at_screen_boundaries_and_survives_help_and_resizing() {
        use crate::{inspector::InspectorFieldId, mapping_dialog::MappingMove, unicode::CodePoint};

        let mut state =
            fixtures::mapping_dialog(CodePoint::from('ﷺ'), InspectorFieldId::Decomposition);
        assert_eq!(
            VisibleScreen::for_state(&state),
            VisibleScreen::MappingDialog
        );
        resize_active_view(
            &mut state,
            Rect::new(0, 0, 100, 30),
            &ResolvedKeymap::default(),
        );
        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveMappingDialog(MappingMove::Last)
        ));
        resize_active_view(
            &mut state,
            Rect::new(0, 0, 60, 16),
            &ResolvedKeymap::default(),
        );
        let dialog = state.mapping_dialog().unwrap();
        assert_eq!(dialog.selected_index(), 17);
        assert!(dialog.visible_range().contains(&17));
        assert!(transition_requires_clear(&mut state, Action::ToggleHelp));
        assert!(transition_requires_clear(&mut state, Action::CloseHelp));
        assert_eq!(
            VisibleScreen::for_state(&state),
            VisibleScreen::MappingDialog
        );
        assert!(transition_requires_clear(
            &mut state,
            Action::InspectMappingSelection
        ));
        assert_eq!(VisibleScreen::for_state(&state), VisibleScreen::Inspector);
    }

    #[test]
    fn copy_dialog_clears_on_open_help_return_and_close_but_not_candidate_changes() {
        let mut state = fixtures::sequence();
        assert!(transition_requires_clear(
            &mut state,
            Action::OpenCopyDialog
        ));
        assert!(!transition_requires_clear(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::Next)
        ));
        assert!(transition_requires_clear(&mut state, Action::ToggleHelp));
        assert!(transition_requires_clear(&mut state, Action::CloseHelp));
        assert_eq!(VisibleScreen::for_state(&state), VisibleScreen::CopyDialog);
        assert!(transition_requires_clear(
            &mut state,
            Action::CloseCopyDialog
        ));
        assert_eq!(VisibleScreen::for_state(&state), VisibleScreen::Sequence);
    }

    #[test]
    fn dialog_copy_closes_only_on_success_and_keeps_failures_available_for_retry() {
        let mut state = AppState::with_sequence("A\u{0301}\t\r\n\u{1b}".to_owned());
        update(&mut state, Action::OpenCopyDialog);
        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::Last),
        );
        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::NextFormat),
        );
        let mut failing = TestClipboard::failing(ClipboardError::Busy);
        update(&mut state, Action::CopyDialogSelection);
        handle_clipboard_request(&mut state, &mut failing);
        assert_eq!(failing.writes, [r#""A\u0301\t\r\n\u001B""#]);
        assert_eq!(state.copy_dialog().unwrap().selected_index(), 2);
        assert_eq!(
            state
                .copy_dialog()
                .unwrap()
                .selected_format(state.copy_source().unwrap()),
            crate::unicode::representation::TextFormat::JsonString
        );
        assert_eq!(
            state.footer_status().unwrap().message(),
            "Clipboard is busy"
        );
        assert_eq!(
            state.footer_status().unwrap().level(),
            crate::app::FooterStatusLevel::Warning
        );
        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::Previous),
        );
        assert!(state.footer_status().is_none());
        assert_eq!(state.copy_dialog().unwrap().selected_index(), 1);
        update(
            &mut state,
            Action::MoveCopyDialog(crate::copy_dialog::CopyMove::Last),
        );
        let mut succeeding = TestClipboard::succeeding();
        update(&mut state, Action::CopyDialogSelection);
        handle_clipboard_request(&mut state, &mut succeeding);
        assert_eq!(succeeding.writes, failing.writes);
        assert!(state.copy_dialog().is_none());
        assert_eq!(
            state.footer_status().unwrap().message(),
            "Copied Whole Text as JSON String (Input)"
        );
        assert_eq!(state.sequence().unwrap().selected_index(), 0);
    }

    #[test]
    fn reports_a_successful_character_copy_without_echoing_the_character() {
        let mut state = fixtures::startup();
        let mut clipboard = TestClipboard::succeeding();
        update(&mut state, Action::CopyInspectorValue);

        handle_clipboard_request(&mut state, &mut clipboard);

        assert_eq!(clipboard.writes, ["A"]);
        let status = state.footer_status().unwrap();
        assert_eq!(status.level(), FooterStatusLevel::Info);
        assert_eq!(status.message(), "Copied Character: U+0041");
    }

    #[test]
    fn copies_normalized_text_without_copying_escapes_or_echoing_controls() {
        let mut state = AppState::with_sequence("A\u{0301}\t\n\u{1b}①".to_owned());
        let mut clipboard = TestClipboard::succeeding();
        update(&mut state, Action::OpenNormalization);
        update(&mut state, Action::CopyNormalizationResult);
        handle_clipboard_request(&mut state, &mut clipboard);
        assert_eq!(clipboard.writes, ["Á\t\n\u{1b}①"]);
        assert_eq!(
            state.footer_status().unwrap().message(),
            "Copied NFC Result"
        );
        assert_eq!(
            state.footer_status().unwrap().level(),
            FooterStatusLevel::Info
        );
        update(
            &mut state,
            Action::MoveNormalization(crate::normalization::NormalizationMove::Next),
        );
        assert!(state.footer_status().is_none());
        let mut failing = TestClipboard::failing(ClipboardError::Unavailable);
        update(&mut state, Action::CopyNormalizationResult);
        handle_clipboard_request(&mut state, &mut failing);
        assert_eq!(
            state.footer_status().unwrap().message(),
            "Clipboard is unavailable"
        );
    }

    #[test]
    fn reports_an_unavailable_value_without_calling_the_clipboard() {
        let mut state = fixtures::surrogate();
        let mut clipboard = TestClipboard::succeeding();
        update(&mut state, Action::CopyInspectorValue);

        handle_clipboard_request(&mut state, &mut clipboard);

        assert!(clipboard.writes.is_empty());
        let status = state.footer_status().unwrap();
        assert_eq!(status.level(), FooterStatusLevel::Warning);
        assert_eq!(status.message(), "No value to copy: Character");
    }

    #[test]
    fn reports_clipboard_failures_as_warnings() {
        let mut state = fixtures::startup();
        let mut clipboard = TestClipboard::failing(ClipboardError::Busy);
        update(&mut state, Action::CopyInspectorValue);

        handle_clipboard_request(&mut state, &mut clipboard);

        let status = state.footer_status().unwrap();
        assert_eq!(status.level(), FooterStatusLevel::Warning);
        assert_eq!(status.message(), "Clipboard is busy");
    }

    #[test]
    fn copies_all_lines_of_the_current_property() {
        let mut state = fixtures::details_aliases();
        update(
            &mut state,
            Action::ResizeInspectorViewport {
                viewport_height: 10,
                document_height: 22,
                field_ranges: (0..22).map(|index| index..index + 1).collect(),
                groups: Vec::new(),
            },
        );
        for _ in 0..3 {
            update(&mut state, Action::MoveInspector(InspectorMove::NextField));
        }
        let mut clipboard = TestClipboard::succeeding();

        update(&mut state, Action::CopyInspectorValue);
        handle_clipboard_request(&mut state, &mut clipboard);

        assert_eq!(clipboard.writes, ["NULL — control\nNUL — abbreviation"]);
        assert_eq!(state.footer_status().unwrap().message(), "Copied Aliases");
    }
}
