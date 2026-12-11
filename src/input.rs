#[cfg(test)]
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::crossterm::event::{KeyEvent, KeyEventKind};
use tui_input::backend::crossterm::to_input_request;

use crate::{
    app::{Action, AppState, CodePointMove, View},
    bookmarks::BookmarkMove,
    browser::{BrowseLevel, BrowseMove},
    copy_dialog::CopyMove,
    help::HelpMove,
    inspector::InspectorMove,
    keybindings::{Command, Context, KeyChord, ResolvedKeymap},
    mapping_dialog::MappingMove,
    normalization::NormalizationMove,
    search::SearchMove,
    sequence::SequenceMove,
    viewport::DocumentMove,
};

pub fn action_for_key(state: &AppState, key: KeyEvent, keymap: &ResolvedKeymap) -> Option<Action> {
    if !matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
        return None;
    }

    let chord = KeyChord::from_event(key);
    let base_context = context_for_state(state);
    let resolved = if state.help().is_open() {
        keymap
            .resolve(Context::Help, chord)
            .map(|command| (Context::Help, command))
            .or_else(|| {
                keymap
                    .resolve(Context::Global, chord)
                    .map(|command| (Context::Global, command))
            })
    } else {
        keymap
            .resolve(Context::Global, chord)
            .map(|command| (Context::Global, command))
            .or_else(|| {
                keymap
                    .resolve(base_context, chord)
                    .map(|command| (base_context, command))
            })
    };

    if let Some((context, command)) = resolved {
        if key.kind == KeyEventKind::Repeat && !command.is_repeatable() {
            return None;
        }
        if context == Context::BrowseBlock
            && command == Command::Close
            && state.browse().unwrap().block_filter().is_some()
        {
            return Some(Action::CloseBlockFilter);
        }
        if context == Context::Bookmarks
            && command == Command::Close
            && state.bookmarks().filter().is_some()
        {
            return Some(Action::CloseBookmarkFilter);
        }
        return action_for_command(context, command);
    }

    if !state.help().is_open() {
        let request = to_input_request(&ratatui::crossterm::event::Event::Key(key));
        return match base_context {
            Context::Search => request.map(Action::EditSearch),
            Context::BrowseBlockFilter => request.map(Action::EditBlockFilter),
            Context::BookmarksFilter => request.map(Action::EditBookmarkFilter),
            _ => None,
        };
    }

    None
}

pub fn context_for_state(state: &AppState) -> Context {
    if state.property().is_some() {
        Context::Property
    } else if state.mapping_dialog().is_some() {
        Context::MappingDialog
    } else if state.copy_dialog().is_some() {
        Context::CopyDialog
    } else {
        view_context_for_state(state)
    }
}

pub fn view_context_for_state(state: &AppState) -> Context {
    match state.view() {
        View::Inspector => Context::Inspector,
        View::Search => Context::Search,
        View::Bookmarks if state.bookmarks().is_editing_filter() => Context::BookmarksFilter,
        View::Bookmarks => Context::Bookmarks,
        View::Sequence => {
            if state.showing_normalization_result() {
                Context::NormalizationResult
            } else {
                Context::Sequence
            }
        }
        View::Normalization => Context::Normalization,
        View::Browser => {
            let browse = state
                .browse()
                .expect("the browser view always has browse state");
            match browse.level() {
                BrowseLevel::Plane => Context::BrowsePlane,
                BrowseLevel::Range => Context::BrowseRange,
                BrowseLevel::Block if browse.is_editing_block_filter() => {
                    Context::BrowseBlockFilter
                }
                BrowseLevel::Block => Context::BrowseBlock,
                BrowseLevel::CodePointTable => Context::BrowseCodePoints,
            }
        }
    }
}

#[rustfmt::skip]
fn action_for_command(context: Context, command: Command) -> Option<Action> {
    use crate::keybindings::{Command as C, Context as X};

    match (context, command) {
        (_, C::Quit) => Some(Action::Quit),
        (_, C::Help) => Some(Action::ToggleHelp),
        (X::Inspector | X::Sequence | X::Normalization | X::NormalizationResult, C::OpenCopyDialog) => Some(Action::OpenCopyDialog),
        (X::CopyDialog, C::Close) => Some(Action::CloseCopyDialog),
        (X::CopyDialog, C::MoveUp) => Some(Action::MoveCopyDialog(CopyMove::Previous)),
        (X::CopyDialog, C::MoveDown) => Some(Action::MoveCopyDialog(CopyMove::Next)),
        (X::CopyDialog, C::MoveLeft) => Some(Action::MoveCopyDialog(CopyMove::PreviousFormat)),
        (X::CopyDialog, C::MoveRight) => Some(Action::MoveCopyDialog(CopyMove::NextFormat)),
        (X::CopyDialog, C::First) => Some(Action::MoveCopyDialog(CopyMove::First)),
        (X::CopyDialog, C::Last) => Some(Action::MoveCopyDialog(CopyMove::Last)),
        (X::CopyDialog, C::Activate) => Some(Action::CopyDialogSelection),
        (X::MappingDialog, C::Close) => Some(Action::CloseMappingDialog),
        (X::MappingDialog, C::MoveUp) => Some(Action::MoveMappingDialog(MappingMove::Previous)),
        (X::MappingDialog, C::MoveDown) => Some(Action::MoveMappingDialog(MappingMove::Next)),
        (X::MappingDialog, C::First) => Some(Action::MoveMappingDialog(MappingMove::First)),
        (X::MappingDialog, C::Last) => Some(Action::MoveMappingDialog(MappingMove::Last)),
        (X::MappingDialog, C::Activate) => Some(Action::InspectMappingSelection),
        (X::Help, C::Close) => Some(Action::CloseHelp),
        (X::Help, C::MoveUp) => Some(Action::MoveHelp(HelpMove::LineBackward)),
        (X::Help, C::MoveDown) => Some(Action::MoveHelp(HelpMove::LineForward)),
        (X::Help, C::PageUp) => Some(Action::MoveHelp(HelpMove::PageBackward)),
        (X::Help, C::PageDown) => Some(Action::MoveHelp(HelpMove::PageForward)),
        (X::Help, C::First) => Some(Action::MoveHelp(HelpMove::First)),
        (X::Help, C::Last) => Some(Action::MoveHelp(HelpMove::Last)),
        (X::Inspector, C::PreviousCodePoint) => Some(Action::MoveCodePoint(CodePointMove::Previous)),
        (X::Inspector, C::NextCodePoint) => Some(Action::MoveCodePoint(CodePointMove::Next)),
        (X::Inspector, C::MoveUp) => Some(Action::MoveInspector(InspectorMove::PreviousField)),
        (X::Inspector, C::MoveDown) => Some(Action::MoveInspector(InspectorMove::NextField)),
        (X::Inspector, C::PreviousGroup) => Some(Action::MoveInspector(InspectorMove::PreviousGroup)),
        (X::Inspector, C::NextGroup) => Some(Action::MoveInspector(InspectorMove::NextGroup)),
        (X::Inspector, C::PageUp) => Some(Action::MoveInspector(InspectorMove::PageBackward)),
        (X::Inspector, C::PageDown) => Some(Action::MoveInspector(InspectorMove::PageForward)),
        (X::Inspector, C::First) => Some(Action::MoveInspector(InspectorMove::First)),
        (X::Inspector, C::Last) => Some(Action::MoveInspector(InspectorMove::Last)),
        (X::Inspector, C::Activate) => Some(Action::ActivateInspectorField),
        (X::Inspector, C::ExplainProperty) => Some(Action::OpenProperty),
        (X::Property, C::Close) => Some(Action::CloseProperty),
        (X::Property, C::MoveUp) => Some(Action::MoveProperty(DocumentMove::LineBackward)),
        (X::Property, C::MoveDown) => Some(Action::MoveProperty(DocumentMove::LineForward)),
        (X::Property, C::PageUp) => Some(Action::MoveProperty(DocumentMove::PageBackward)),
        (X::Property, C::PageDown) => Some(Action::MoveProperty(DocumentMove::PageForward)),
        (X::Property, C::First) => Some(Action::MoveProperty(DocumentMove::First)),
        (X::Property, C::Last) => Some(Action::MoveProperty(DocumentMove::Last)),
        (X::Property, C::OpenReference) => Some(Action::OpenPropertyReference),
        (X::Property, C::CopyReferenceUrl) => Some(Action::CopyPropertyReference),
        (X::Inspector, C::CopyValue) => Some(Action::CopyInspectorValue),
        (X::Inspector, C::ToggleProperties) => Some(Action::ToggleInspectorProperties),
        (X::Inspector, C::OpenSearch) => Some(Action::OpenSearch),
        (X::Inspector, C::OpenBookmarks) => Some(Action::OpenBookmarks),
        (X::Inspector | X::Bookmarks, C::ToggleBookmark) => Some(Action::ToggleBookmark),
        (X::Bookmarks, C::Close) => Some(Action::CloseBookmarks),
        (X::Bookmarks, C::MoveUp) => Some(Action::MoveBookmarks(BookmarkMove::Previous)),
        (X::Bookmarks, C::MoveDown) => Some(Action::MoveBookmarks(BookmarkMove::Next)),
        (X::Bookmarks, C::PageUp) => Some(Action::MoveBookmarks(BookmarkMove::PageBackward)),
        (X::Bookmarks, C::PageDown) => Some(Action::MoveBookmarks(BookmarkMove::PageForward)),
        (X::Bookmarks, C::First) => Some(Action::MoveBookmarks(BookmarkMove::First)),
        (X::Bookmarks, C::Last) => Some(Action::MoveBookmarks(BookmarkMove::Last)),
        (X::Bookmarks, C::Activate) => Some(Action::InspectBookmark),
        (X::Bookmarks, C::SwitchSort) => Some(Action::SwitchBookmarkSort),
        (X::Bookmarks, C::OpenFilter) => Some(Action::OpenBookmarkFilter),
        (X::BookmarksFilter, C::ApplyFilter) => Some(Action::ApplyBookmarkFilter),
        (X::BookmarksFilter, C::Close) => Some(Action::CloseBookmarkFilter),
        (X::Inspector, C::BrowsePlanes) => Some(Action::OpenBrowser(BrowseLevel::Plane)),
        (X::Inspector, C::BrowseRanges) => Some(Action::OpenBrowser(BrowseLevel::Range)),
        (X::Inspector, C::BrowseBlocks) => Some(Action::OpenBrowser(BrowseLevel::Block)),
        (X::Inspector, C::BrowseCodePoints) => Some(Action::OpenBrowser(BrowseLevel::CodePointTable)),
        (X::Inspector, C::Back) => Some(Action::BackInspector),
        (X::Search, C::PreviousResult) => Some(Action::MoveSearch(SearchMove::Previous)),
        (X::Search, C::NextResult) => Some(Action::MoveSearch(SearchMove::Next)),
        (X::Search, C::InspectResult) => Some(Action::InspectSearchResult),
        (X::Search, C::Close) => Some(Action::CloseSearch),
        (X::Sequence, C::MoveUp) => Some(Action::MoveSequence(SequenceMove::Previous)),
        (X::Sequence, C::MoveDown) => Some(Action::MoveSequence(SequenceMove::Next)),
        (X::Sequence | X::NormalizationResult, C::PreviousGroup) => Some(Action::MoveSequence(SequenceMove::PreviousGroup)),
        (X::Sequence | X::NormalizationResult, C::NextGroup) => Some(Action::MoveSequence(SequenceMove::NextGroup)),
        (X::Sequence, C::First) => Some(Action::MoveSequence(SequenceMove::First)),
        (X::Sequence, C::Last) => Some(Action::MoveSequence(SequenceMove::Last)),
        (X::Sequence, C::Activate) => Some(Action::InspectSequenceCodePoint),
        (X::Sequence, C::Normalize) => Some(Action::OpenNormalization),
        (X::Normalization, C::MoveUp) => Some(Action::MoveNormalization(NormalizationMove::Previous)),
        (X::Normalization, C::MoveDown) => Some(Action::MoveNormalization(NormalizationMove::Next)),
        (X::Normalization, C::First) => Some(Action::MoveNormalization(NormalizationMove::First)),
        (X::Normalization, C::Last) => Some(Action::MoveNormalization(NormalizationMove::Last)),
        (X::Normalization, C::Back | C::Close) => Some(Action::CloseNormalization),
        (X::Normalization, C::Activate) => Some(Action::InspectNormalizationResult),
        (X::Normalization, C::CopyValue) => Some(Action::CopyNormalizationResult),
        (X::NormalizationResult, C::MoveUp) => Some(Action::MoveSequence(SequenceMove::Previous)),
        (X::NormalizationResult, C::MoveDown) => Some(Action::MoveSequence(SequenceMove::Next)),
        (X::NormalizationResult, C::First) => Some(Action::MoveSequence(SequenceMove::First)),
        (X::NormalizationResult, C::Last) => Some(Action::MoveSequence(SequenceMove::Last)),
        (X::NormalizationResult, C::Activate) => Some(Action::InspectSequenceCodePoint),
        (X::NormalizationResult, C::Back | C::Close) => Some(Action::ReturnToNormalization),
        (X::BrowseBlock, C::OpenFilter) => Some(Action::OpenBlockFilter),
        (X::BrowseBlockFilter, C::Close) => Some(Action::CloseBlockFilter),
        (X::BrowseBlockFilter, C::ApplyFilter) => Some(Action::ApplyBlockFilter),
        (X::BrowsePlane | X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::MoveUp) => Some(Action::MoveBrowser(BrowseMove::Up)),
        (X::BrowsePlane | X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::MoveDown) => Some(Action::MoveBrowser(BrowseMove::Down)),
        (X::BrowsePlane | X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::First) => Some(Action::MoveBrowser(BrowseMove::First)),
        (X::BrowsePlane | X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::Last) => Some(Action::MoveBrowser(BrowseMove::Last)),
        (X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::PageUp) => Some(Action::MoveBrowser(BrowseMove::LargeBackward)),
        (X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::PageDown) => Some(Action::MoveBrowser(BrowseMove::LargeForward)),
        (X::BrowseCodePoints, C::MoveLeft) => Some(Action::MoveBrowser(BrowseMove::Left)),
        (X::BrowseCodePoints, C::MoveRight) => Some(Action::MoveBrowser(BrowseMove::Right)),
        (X::BrowsePlane | X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::Activate) => Some(Action::AdvanceBrowser),
        (X::BrowsePlane | X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::Back) => Some(Action::BackBrowser),
        (X::BrowsePlane | X::BrowseRange | X::BrowseBlock | X::BrowseCodePoints, C::Close) => Some(Action::CloseBrowser),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::unicode::CodePoint;
    use rstest::rstest;
    use tui_input::InputRequest;

    use super::*;

    fn action_for_key(state: &AppState, key: KeyEvent) -> Option<Action> {
        super::action_for_key(state, key, &ResolvedKeymap::default())
    }

    #[test]
    fn bookmark_keys_are_scoped_and_help_and_key_repeat_do_not_change_bookmarks() {
        let key = |character| KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE);
        let mut state = AppState::default();
        state.set_bookmarks(vec![crate::bookmarks::Bookmark::new(
            CodePoint::from('A'),
            jiff::Timestamp::UNIX_EPOCH,
        )]);
        assert_eq!(
            action_for_key(&state, key('m')),
            Some(Action::ToggleBookmark)
        );
        assert_eq!(
            action_for_key(&state, key('M')),
            Some(Action::OpenBookmarks)
        );
        assert_eq!(action_for_key(&state, key('s')), None);
        let mut repeat = key('m');
        repeat.kind = KeyEventKind::Repeat;
        assert_eq!(action_for_key(&state, repeat), None);
        crate::app::update(&mut state, Action::OpenBookmarks);
        assert_eq!(
            action_for_key(&state, key('j')),
            Some(Action::MoveBookmarks(BookmarkMove::Next))
        );
        assert_eq!(
            action_for_key(&state, key('m')),
            Some(Action::ToggleBookmark)
        );
        assert_eq!(
            action_for_key(&state, key('s')),
            Some(Action::SwitchBookmarkSort)
        );
        let mut repeat = key('s');
        repeat.kind = KeyEventKind::Repeat;
        assert_eq!(action_for_key(&state, repeat), None);
        crate::app::update(&mut state, Action::ToggleHelp);
        assert_eq!(action_for_key(&state, key('s')), None);
        crate::app::update(&mut state, Action::CloseHelp);
        crate::app::update(&mut state, Action::InspectBookmark);
        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE)
            ),
            Some(Action::BackInspector)
        );
        crate::app::update(&mut state, Action::ToggleHelp);
        assert_eq!(action_for_key(&state, key('m')), None);
        assert_eq!(
            action_for_key(&search_state(), key('M')),
            Some(Action::EditSearch(InputRequest::InsertChar('M')))
        );
        assert_eq!(
            action_for_key(&search_state(), key('s')),
            Some(Action::EditSearch(InputRequest::InsertChar('s')))
        );
    }

    #[test]
    fn mapping_dialog_keys_own_input_and_yield_to_help() {
        use crate::{fixtures, inspector::InspectorFieldId};

        let mut state =
            fixtures::mapping_dialog(CodePoint::from('ß'), InspectorFieldId::UppercaseMapping);
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert_eq!(context_for_state(&state), Context::MappingDialog);
        for (code, action) in [
            (
                KeyCode::Up,
                Action::MoveMappingDialog(MappingMove::Previous),
            ),
            (KeyCode::Down, Action::MoveMappingDialog(MappingMove::Next)),
            (
                KeyCode::Char('g'),
                Action::MoveMappingDialog(MappingMove::First),
            ),
            (
                KeyCode::Char('G'),
                Action::MoveMappingDialog(MappingMove::Last),
            ),
            (KeyCode::Enter, Action::InspectMappingSelection),
            (KeyCode::Esc, Action::CloseMappingDialog),
        ] {
            assert_eq!(action_for_key(&state, key(code)), Some(action));
        }
        for code in [
            KeyCode::Char('q'),
            KeyCode::Char('Y'),
            KeyCode::Char('e'),
            KeyCode::Char('/'),
            KeyCode::Left,
            KeyCode::Backspace,
        ] {
            assert_eq!(action_for_key(&state, key(code)), None);
        }
        let mut repeat = key(KeyCode::Down);
        repeat.kind = KeyEventKind::Repeat;
        assert_eq!(
            action_for_key(&state, repeat),
            Some(Action::MoveMappingDialog(MappingMove::Next))
        );
        repeat.code = KeyCode::Enter;
        assert_eq!(action_for_key(&state, repeat), None);
        crate::app::update(&mut state, Action::ToggleHelp);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseHelp)
        );
        assert_eq!(action_for_key(&state, key(KeyCode::Enter)), None);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Down)),
            Some(Action::MoveHelp(HelpMove::LineForward))
        );
        crate::app::update(&mut state, Action::CloseHelp);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseMappingDialog)
        );
    }

    #[test]
    fn copy_keys_are_scoped_to_sequence_and_dialog_and_help_takes_precedence() {
        let mut state = AppState::with_sequence("A\u{0301}".to_owned());
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('Y'))),
            Some(Action::OpenCopyDialog)
        );
        crate::app::update(&mut state, Action::OpenNormalization);
        crate::app::update(&mut state, Action::InspectNormalizationResult);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('Y'))),
            Some(Action::OpenCopyDialog)
        );
        crate::app::update(&mut state, Action::OpenCopyDialog);
        assert_eq!(context_for_state(&state), Context::CopyDialog);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Enter)),
            Some(Action::CopyDialogSelection)
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('j'))),
            Some(Action::MoveCopyDialog(CopyMove::Next))
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Left)),
            Some(Action::MoveCopyDialog(CopyMove::PreviousFormat))
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Right)),
            Some(Action::MoveCopyDialog(CopyMove::NextFormat))
        );
        for code in [
            KeyCode::Char('n'),
            KeyCode::Char(']'),
            KeyCode::Char('q'),
            KeyCode::Backspace,
        ] {
            assert_eq!(action_for_key(&state, key(code)), None);
        }
        crate::app::update(&mut state, Action::ToggleHelp);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseHelp)
        );
        assert_eq!(action_for_key(&state, key(KeyCode::Enter)), None);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('j'))),
            Some(Action::MoveHelp(HelpMove::LineForward))
        );
        crate::app::update(&mut state, Action::CloseHelp);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseCopyDialog)
        );
        let mut search = AppState::default();
        crate::app::update(&mut search, Action::OpenSearch);
        assert_eq!(
            action_for_key(&search, key(KeyCode::Char('Y'))),
            Some(Action::EditSearch(InputRequest::InsertChar('Y')))
        );
    }

    #[test]
    fn normalization_keys_follow_the_current_navigation_context() {
        let mut state = AppState::with_sequence("A\u{0301}".to_owned());
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('n'))),
            Some(Action::OpenNormalization)
        );
        crate::app::update(&mut state, Action::OpenNormalization);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('j'))),
            Some(Action::MoveNormalization(NormalizationMove::Next))
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Enter)),
            Some(Action::InspectNormalizationResult)
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('y'))),
            Some(Action::CopyNormalizationResult)
        );
        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new_with_kind(
                    KeyCode::Char('y'),
                    KeyModifiers::NONE,
                    KeyEventKind::Repeat
                )
            ),
            None
        );
        crate::app::update(&mut state, Action::InspectNormalizationResult);
        assert_eq!(context_for_state(&state), Context::NormalizationResult);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::ReturnToNormalization)
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Backspace)),
            Some(Action::ReturnToNormalization)
        );
        assert_eq!(action_for_key(&state, key(KeyCode::Char('n'))), None);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Enter)),
            Some(Action::InspectSequenceCodePoint)
        );
    }

    #[test]
    fn lowercase_q_requests_quit() {
        let state = AppState::default();
        let action = action_for_key(
            &state,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
        );

        assert_eq!(action, Some(Action::Quit));
    }

    #[test]
    fn escape_requests_quit() {
        let state = AppState::default();
        let action = action_for_key(&state, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        assert_eq!(action, Some(Action::Quit));
    }

    #[test]
    fn control_c_requests_quit_in_every_state() {
        let states = [
            AppState::default(),
            browser_state(BrowseLevel::Plane),
            search_state(),
        ];
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);

        for state in states {
            assert_eq!(action_for_key(&state, key), Some(Action::Quit));
        }
    }

    #[rstest]
    #[case('p', BrowseLevel::Plane)]
    #[case('r', BrowseLevel::Range)]
    #[case('b', BrowseLevel::Block)]
    #[case('c', BrowseLevel::CodePointTable)]
    fn browser_shortcuts_open_the_requested_level(#[case] key: char, #[case] level: BrowseLevel) {
        let state = AppState::default();

        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE)
            ),
            Some(Action::OpenBrowser(level))
        );
    }

    #[rstest]
    #[case('o')]
    fn former_shortcuts_are_unassigned(#[case] key: char) {
        let state = AppState::default();

        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE)
            ),
            None
        );
    }

    #[test]
    fn slash_opens_search_from_the_inspector() {
        let state = AppState::default();

        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE)
            ),
            Some(Action::OpenSearch)
        );
    }

    #[test]
    fn configured_keys_replace_defaults_in_runtime_dispatch() {
        let config: crate::keybindings::OptionalKeybindings = toml::from_str(
            r#"
                [inspector]
                next_code_point = ["n"]
            "#,
        )
        .unwrap();
        let keymap = ResolvedKeymap::with_config(config.into()).unwrap();
        let state = AppState::default();

        assert_eq!(
            super::action_for_key(
                &state,
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE),
                &keymap,
            ),
            Some(Action::MoveCodePoint(CodePointMove::Next))
        );
        assert_eq!(
            super::action_for_key(
                &state,
                KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
                &keymap,
            ),
            None
        );
    }

    #[test]
    fn group_keys_repeat_in_supported_contexts_and_are_inactive_under_help() {
        let mut result = AppState::with_sequence("A\u{0301}B".to_owned());
        crate::app::update(&mut result, Action::OpenNormalization);
        crate::app::update(&mut result, Action::InspectNormalizationResult);

        for mut state in [
            AppState::default(),
            AppState::with_sequence("A\u{0301}B".to_owned()),
            result,
        ] {
            for (key, inspector_move, sequence_move) in [
                (
                    '[',
                    InspectorMove::PreviousGroup,
                    SequenceMove::PreviousGroup,
                ),
                (']', InspectorMove::NextGroup, SequenceMove::NextGroup),
            ] {
                let expected = if state.view() == View::Inspector {
                    Action::MoveInspector(inspector_move)
                } else {
                    Action::MoveSequence(sequence_move)
                };
                for kind in [KeyEventKind::Press, KeyEventKind::Repeat] {
                    assert_eq!(
                        action_for_key(
                            &state,
                            KeyEvent::new_with_kind(KeyCode::Char(key), KeyModifiers::NONE, kind,)
                        ),
                        Some(expected.clone())
                    );
                }
                assert_eq!(
                    action_for_key(
                        &state,
                        KeyEvent::new_with_kind(
                            KeyCode::Char(key),
                            KeyModifiers::NONE,
                            KeyEventKind::Release,
                        )
                    ),
                    None
                );
            }
            crate::app::update(&mut state, Action::ToggleHelp);
            for key in ['[', ']'] {
                assert_eq!(
                    action_for_key(
                        &state,
                        KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE)
                    ),
                    None
                );
            }
        }
    }

    #[rstest]
    #[case(KeyCode::Up, KeyModifiers::NONE, InspectorMove::PreviousField)]
    #[case(KeyCode::Char('k'), KeyModifiers::NONE, InspectorMove::PreviousField)]
    #[case(KeyCode::Down, KeyModifiers::NONE, InspectorMove::NextField)]
    #[case(KeyCode::Char('j'), KeyModifiers::NONE, InspectorMove::NextField)]
    #[case(KeyCode::Char('['), KeyModifiers::NONE, InspectorMove::PreviousGroup)]
    #[case(KeyCode::Char(']'), KeyModifiers::NONE, InspectorMove::NextGroup)]
    #[case(KeyCode::Char('u'), KeyModifiers::CONTROL, InspectorMove::PageBackward)]
    #[case(KeyCode::Char('d'), KeyModifiers::CONTROL, InspectorMove::PageForward)]
    #[case(KeyCode::Char('g'), KeyModifiers::NONE, InspectorMove::First)]
    #[case(KeyCode::Char('G'), KeyModifiers::SHIFT, InspectorMove::Last)]
    fn inspector_scroll_keys_map_to_viewport_movements(
        #[case] code: KeyCode,
        #[case] modifiers: KeyModifiers,
        #[case] movement: InspectorMove,
    ) {
        assert_eq!(
            action_for_key(&AppState::default(), KeyEvent::new(code, modifiers)),
            Some(Action::MoveInspector(movement))
        );
    }

    #[rstest]
    #[case(KeyCode::Left, CodePointMove::Previous)]
    #[case(KeyCode::Char('h'), CodePointMove::Previous)]
    #[case(KeyCode::Right, CodePointMove::Next)]
    #[case(KeyCode::Char('l'), CodePointMove::Next)]
    fn inspector_horizontal_keys_move_to_adjacent_code_points(
        #[case] code: KeyCode,
        #[case] movement: CodePointMove,
    ) {
        assert_eq!(
            action_for_key(
                &AppState::default(),
                KeyEvent::new(code, KeyModifiers::NONE)
            ),
            Some(Action::MoveCodePoint(movement))
        );
    }

    #[test]
    fn adjacent_code_point_movement_repeats_but_release_does_not() {
        let state = AppState::default();
        let repeated =
            KeyEvent::new_with_kind(KeyCode::Right, KeyModifiers::NONE, KeyEventKind::Repeat);
        let released =
            KeyEvent::new_with_kind(KeyCode::Right, KeyModifiers::NONE, KeyEventKind::Release);

        assert_eq!(
            action_for_key(&state, repeated),
            Some(Action::MoveCodePoint(CodePointMove::Next))
        );
        assert_eq!(action_for_key(&state, released), None);
    }

    #[test]
    fn inspector_scroll_repeats_but_release_does_not() {
        let state = AppState::default();
        let repeated =
            KeyEvent::new_with_kind(KeyCode::Down, KeyModifiers::NONE, KeyEventKind::Repeat);
        let released =
            KeyEvent::new_with_kind(KeyCode::Down, KeyModifiers::NONE, KeyEventKind::Release);

        assert_eq!(
            action_for_key(&state, repeated),
            Some(Action::MoveInspector(InspectorMove::NextField))
        );
        assert_eq!(action_for_key(&state, released), None);
    }

    #[rstest]
    #[case(KeyCode::Char('y'), Action::CopyInspectorValue)]
    #[case(KeyCode::Char('Y'), Action::OpenCopyDialog)]
    #[case(KeyCode::Char('a'), Action::ToggleInspectorProperties)]
    #[case(KeyCode::Enter, Action::ActivateInspectorField)]
    fn inspector_commands_do_not_repeat(#[case] key: KeyCode, #[case] action: Action) {
        let state = AppState::default();
        let pressed = KeyEvent::new(key, KeyModifiers::NONE);
        let repeated = KeyEvent::new_with_kind(key, KeyModifiers::NONE, KeyEventKind::Repeat);

        assert_eq!(action_for_key(&state, pressed), Some(action));
        assert_eq!(action_for_key(&state, repeated), None);
    }

    #[test]
    fn key_release_has_no_action() {
        let state = AppState::default();
        let action = action_for_key(
            &state,
            KeyEvent::new_with_kind(
                KeyCode::Char('q'),
                KeyModifiers::NONE,
                KeyEventKind::Release,
            ),
        );

        assert_eq!(action, None);
    }

    #[rstest]
    #[case(KeyCode::Up, KeyModifiers::NONE, SearchMove::Previous)]
    #[case(KeyCode::Char('p'), KeyModifiers::CONTROL, SearchMove::Previous)]
    #[case(KeyCode::Down, KeyModifiers::NONE, SearchMove::Next)]
    #[case(KeyCode::Char('n'), KeyModifiers::CONTROL, SearchMove::Next)]
    fn search_movement_keys_map_to_previous_and_next(
        #[case] code: KeyCode,
        #[case] modifiers: KeyModifiers,
        #[case] movement: SearchMove,
    ) {
        assert_eq!(
            action_for_key(&search_state(), KeyEvent::new(code, modifiers)),
            Some(Action::MoveSearch(movement))
        );
    }

    #[rstest]
    #[case(KeyCode::Enter, Action::InspectSearchResult)]
    #[case(KeyCode::Esc, Action::CloseSearch)]
    fn search_enter_and_escape_map_to_search_actions(
        #[case] code: KeyCode,
        #[case] expected: Action,
    ) {
        assert_eq!(
            action_for_key(&search_state(), KeyEvent::new(code, KeyModifiers::NONE)),
            Some(expected)
        );
    }

    #[rstest]
    #[case('q')]
    #[case('j')]
    #[case('k')]
    #[case('/')]
    #[case('[')]
    #[case(']')]
    fn text_input_character_keys_edit_the_query(#[case] character: char) {
        for (state, expected) in [
            (
                search_state(),
                Action::EditSearch(InputRequest::InsertChar(character)),
            ),
            (
                block_filter_state(),
                Action::EditBlockFilter(InputRequest::InsertChar(character)),
            ),
            (
                bookmark_filter_state(),
                Action::EditBookmarkFilter(InputRequest::InsertChar(character)),
            ),
        ] {
            assert_eq!(
                action_for_key(
                    &state,
                    KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE)
                ),
                Some(expected)
            );
        }
    }

    #[test]
    fn search_movement_repeats_but_release_does_not() {
        let repeated = KeyEvent::new_with_kind(
            KeyCode::Char('n'),
            KeyModifiers::CONTROL,
            KeyEventKind::Repeat,
        );
        let released = KeyEvent::new_with_kind(
            KeyCode::Char('n'),
            KeyModifiers::CONTROL,
            KeyEventKind::Release,
        );

        assert_eq!(
            action_for_key(&search_state(), repeated),
            Some(Action::MoveSearch(SearchMove::Next))
        );
        assert_eq!(action_for_key(&search_state(), released), None);
    }

    #[test]
    fn f1_toggles_help_in_every_base_view() {
        for state in [
            AppState::default(),
            browser_state(BrowseLevel::Plane),
            search_state(),
        ] {
            assert_eq!(
                action_for_key(&state, KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE)),
                Some(Action::ToggleHelp)
            );
        }
    }

    #[test]
    fn help_keys_do_not_reach_the_base_view_or_search_input() {
        let mut state = search_state();
        crate::app::update(&mut state, Action::ToggleHelp);

        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE)
            ),
            Some(Action::MoveHelp(HelpMove::LineForward))
        );
        assert_eq!(
            action_for_key(&state, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
            Some(Action::CloseHelp)
        );
        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE)
            ),
            None
        );
    }

    #[rstest]
    #[case(KeyCode::Backspace, InputRequest::DeletePrevChar)]
    #[case(KeyCode::Delete, InputRequest::DeleteNextChar)]
    #[case(KeyCode::Left, InputRequest::GoToPrevChar)]
    #[case(KeyCode::Right, InputRequest::GoToNextChar)]
    #[case(KeyCode::Home, InputRequest::GoToStart)]
    #[case(KeyCode::End, InputRequest::GoToEnd)]
    fn text_editing_keys_are_delegated_to_tui_input(
        #[case] code: KeyCode,
        #[case] request: InputRequest,
    ) {
        for (state, expected) in [
            (search_state(), Action::EditSearch(request)),
            (block_filter_state(), Action::EditBlockFilter(request)),
            (bookmark_filter_state(), Action::EditBookmarkFilter(request)),
        ] {
            assert_eq!(
                action_for_key(&state, KeyEvent::new(code, KeyModifiers::NONE)),
                Some(expected)
            );
        }
    }

    #[test]
    fn block_filter_keys_are_scoped_and_yield_to_help() {
        let mut state = browser_state(BrowseLevel::Block);
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('/'))),
            Some(Action::OpenBlockFilter)
        );
        for level in [
            BrowseLevel::Plane,
            BrowseLevel::Range,
            BrowseLevel::CodePointTable,
        ] {
            assert_eq!(
                action_for_key(&browser_state(level), key(KeyCode::Char('/'))),
                None
            );
        }
        crate::app::update(&mut state, Action::OpenBlockFilter);
        assert_eq!(context_for_state(&state), Context::BrowseBlockFilter);
        for (code, modifiers, expected) in [
            (KeyCode::Enter, KeyModifiers::NONE, Action::ApplyBlockFilter),
            (KeyCode::Esc, KeyModifiers::NONE, Action::CloseBlockFilter),
            (KeyCode::Char('c'), KeyModifiers::CONTROL, Action::Quit),
        ] {
            assert_eq!(
                action_for_key(&state, KeyEvent::new(code, modifiers)),
                Some(expected)
            );
        }
        for (code, modifiers) in [
            (KeyCode::Up, KeyModifiers::NONE),
            (KeyCode::Down, KeyModifiers::NONE),
            (KeyCode::PageUp, KeyModifiers::NONE),
            (KeyCode::PageDown, KeyModifiers::NONE),
            (KeyCode::Char('p'), KeyModifiers::CONTROL),
            (KeyCode::Char('n'), KeyModifiers::CONTROL),
        ] {
            for kind in [KeyEventKind::Press, KeyEventKind::Repeat] {
                assert_eq!(
                    action_for_key(&state, KeyEvent::new_with_kind(code, modifiers, kind)),
                    None
                );
            }
        }
        for character in ['j', 'k', 'g', 'G', 'q', '/'] {
            assert_eq!(
                action_for_key(&state, key(KeyCode::Char(character))),
                Some(Action::EditBlockFilter(InputRequest::InsertChar(character)))
            );
        }
        let repeated =
            KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Repeat);
        assert_eq!(action_for_key(&state, repeated), None);
        crate::app::update(&mut state, Action::ToggleHelp);
        assert_eq!(action_for_key(&state, key(KeyCode::Char('x'))), None);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Char('j'))),
            Some(Action::MoveHelp(HelpMove::LineForward))
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseHelp)
        );
    }

    #[test]
    fn applied_block_filter_uses_list_keys_and_can_be_reedited_or_cleared() {
        let mut state = block_filter_state();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        crate::app::update(
            &mut state,
            Action::EditBlockFilter(InputRequest::InsertChar('a')),
        );
        crate::app::update(&mut state, Action::ApplyBlockFilter);
        assert_eq!(context_for_state(&state), Context::BrowseBlock);
        for (code, expected) in [
            (KeyCode::Char('j'), Action::MoveBrowser(BrowseMove::Down)),
            (KeyCode::Char('g'), Action::MoveBrowser(BrowseMove::First)),
            (KeyCode::Enter, Action::AdvanceBrowser),
            (KeyCode::Char('/'), Action::OpenBlockFilter),
            (KeyCode::Esc, Action::CloseBlockFilter),
            (KeyCode::Backspace, Action::BackBrowser),
        ] {
            assert_eq!(action_for_key(&state, key(code)), Some(expected));
        }
        crate::app::update(&mut state, Action::OpenBlockFilter);
        assert_eq!(context_for_state(&state), Context::BrowseBlockFilter);
        assert_eq!(state.browse().unwrap().block_filter().unwrap().value(), "a");
        crate::app::update(&mut state, Action::CloseBlockFilter);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseBrowser)
        );
    }

    fn block_filter_state() -> AppState {
        let mut state = browser_state(BrowseLevel::Block);
        crate::app::update(&mut state, Action::OpenBlockFilter);
        state
    }

    fn bookmark_filter_state() -> AppState {
        let mut state = AppState::default();
        crate::app::update(&mut state, Action::OpenBookmarks);
        crate::app::update(&mut state, Action::OpenBookmarkFilter);
        state
    }

    #[test]
    fn bookmark_filter_keys_switch_context_and_yield_to_help() {
        let mut state = bookmark_filter_state();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert_eq!(context_for_state(&state), Context::BookmarksFilter);
        for character in ['s', 'm', 'j', 'k', 'q', '/'] {
            assert_eq!(
                action_for_key(&state, key(KeyCode::Char(character))),
                Some(Action::EditBookmarkFilter(InputRequest::InsertChar(
                    character
                )))
            );
        }
        assert_eq!(
            action_for_key(&state, key(KeyCode::Enter)),
            Some(Action::ApplyBookmarkFilter)
        );
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseBookmarkFilter)
        );
        crate::app::update(&mut state, Action::ToggleHelp);
        assert_eq!(action_for_key(&state, key(KeyCode::Enter)), None);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseHelp)
        );
        crate::app::update(&mut state, Action::CloseHelp);
        crate::app::update(
            &mut state,
            Action::EditBookmarkFilter(InputRequest::InsertChar('a')),
        );
        crate::app::update(&mut state, Action::ApplyBookmarkFilter);
        assert_eq!(context_for_state(&state), Context::Bookmarks);
        for (code, expected) in [
            (KeyCode::Char('/'), Action::OpenBookmarkFilter),
            (KeyCode::Char('s'), Action::SwitchBookmarkSort),
            (KeyCode::Char('m'), Action::ToggleBookmark),
            (KeyCode::Enter, Action::InspectBookmark),
            (KeyCode::Esc, Action::CloseBookmarkFilter),
        ] {
            assert_eq!(action_for_key(&state, key(code)), Some(expected));
        }
        crate::app::update(&mut state, Action::CloseBookmarkFilter);
        assert_eq!(
            action_for_key(&state, key(KeyCode::Esc)),
            Some(Action::CloseBookmarks)
        );
    }

    #[rustfmt::skip]
    #[rstest]
    #[case(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        Action::AdvanceBrowser
    )]
    #[case(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        Action::CloseBrowser
    )]
    #[case(
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
        Action::Quit
    )]
    fn browser_enter_escape_and_q_map_to_navigation_and_app_actions(
        #[case] key: KeyEvent,
        #[case] expected: Action,
    ) {
        let state = browser_state(BrowseLevel::Range);

        assert_eq!(action_for_key(&state, key), Some(expected));
    }

    #[rstest]
    #[case(BrowseLevel::Range, Some(Action::BackBrowser))]
    #[case(BrowseLevel::Block, Some(Action::BackBrowser))]
    #[case(BrowseLevel::CodePointTable, Some(Action::BackBrowser))]
    #[case(BrowseLevel::Plane, Some(Action::BackBrowser))]
    fn backspace_returns_to_the_previous_screen_or_inspector(
        #[case] level: BrowseLevel,
        #[case] expected: Option<Action>,
    ) {
        let key = KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE);

        assert_eq!(action_for_key(&browser_state(level), key), expected);
    }

    #[rustfmt::skip]
    #[rstest]
    #[case::plane_up(
        BrowseLevel::Plane,
        KeyCode::Up,
        KeyModifiers::NONE,
        Some(BrowseMove::Up)
    )]
    #[case::plane_down(
        BrowseLevel::Plane,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
        Some(BrowseMove::Down)
    )]
    #[case::plane_first(
        BrowseLevel::Plane,
        KeyCode::Char('g'),
        KeyModifiers::NONE,
        Some(BrowseMove::First)
    )]
    #[case::plane_last(
        BrowseLevel::Plane,
        KeyCode::Char('G'),
        KeyModifiers::SHIFT,
        Some(BrowseMove::Last)
    )]
    #[case::plane_left_unassigned(
        BrowseLevel::Plane,
        KeyCode::Left,
        KeyModifiers::NONE,
        None
    )]
    #[case::plane_jump_unassigned(
        BrowseLevel::Plane,
        KeyCode::Char('u'),
        KeyModifiers::CONTROL,
        None
    )]
    #[case::range_up(
        BrowseLevel::Range,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
        Some(BrowseMove::Up)
    )]
    #[case::range_down(
        BrowseLevel::Range,
        KeyCode::Down,
        KeyModifiers::NONE,
        Some(BrowseMove::Down)
    )]
    #[case::range_backward(
        BrowseLevel::Range,
        KeyCode::Char('u'),
        KeyModifiers::CONTROL,
        Some(BrowseMove::LargeBackward)
    )]
    #[case::range_forward(
        BrowseLevel::Range,
        KeyCode::Char('d'),
        KeyModifiers::CONTROL,
        Some(BrowseMove::LargeForward)
    )]
    #[case::range_right_unassigned(
        BrowseLevel::Range,
        KeyCode::Right,
        KeyModifiers::NONE,
        None
    )]
    #[case::block_down(
        BrowseLevel::Block,
        KeyCode::Down,
        KeyModifiers::NONE,
        Some(BrowseMove::Down)
    )]
    #[case::block_forward(
        BrowseLevel::Block,
        KeyCode::Char('d'),
        KeyModifiers::CONTROL,
        Some(BrowseMove::LargeForward)
    )]
    #[case::table_left(
        BrowseLevel::CodePointTable,
        KeyCode::Left,
        KeyModifiers::NONE,
        Some(BrowseMove::Left)
    )]
    #[case::table_right(
        BrowseLevel::CodePointTable,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
        Some(BrowseMove::Right)
    )]
    #[case::table_up(
        BrowseLevel::CodePointTable,
        KeyCode::Up,
        KeyModifiers::NONE,
        Some(BrowseMove::Up)
    )]
    #[case::table_down(
        BrowseLevel::CodePointTable,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
        Some(BrowseMove::Down)
    )]
    #[case::table_backward(
        BrowseLevel::CodePointTable,
        KeyCode::Char('u'),
        KeyModifiers::CONTROL,
        Some(BrowseMove::LargeBackward)
    )]
    #[case::table_forward(
        BrowseLevel::CodePointTable,
        KeyCode::Char('d'),
        KeyModifiers::CONTROL,
        Some(BrowseMove::LargeForward)
    )]
    fn browser_movement_keys_map_by_level(
        #[case] level: BrowseLevel,
        #[case] code: KeyCode,
        #[case] modifiers: KeyModifiers,
        #[case] movement: Option<BrowseMove>,
    ) {
        let state = browser_state(level);

        assert_eq!(
            action_for_key(&state, KeyEvent::new(code, modifiers)),
            movement.map(Action::MoveBrowser)
        );
    }

    #[test]
    fn navigation_repeats_but_release_does_not() {
        let state = browser_state(BrowseLevel::CodePointTable);
        let repeated =
            KeyEvent::new_with_kind(KeyCode::Right, KeyModifiers::NONE, KeyEventKind::Repeat);
        let released =
            KeyEvent::new_with_kind(KeyCode::Right, KeyModifiers::NONE, KeyEventKind::Release);

        assert_eq!(
            action_for_key(&state, repeated),
            Some(Action::MoveBrowser(BrowseMove::Right))
        );
        assert_eq!(action_for_key(&state, released), None);
    }

    #[rstest]
    #[case(KeyCode::Home)]
    #[case(KeyCode::End)]
    #[case(KeyCode::PageUp)]
    #[case(KeyCode::PageDown)]
    fn unassigned_navigation_keys_do_not_have_actions(#[case] code: KeyCode) {
        let state = browser_state(BrowseLevel::CodePointTable);

        assert_eq!(
            action_for_key(&state, KeyEvent::new(code, KeyModifiers::NONE)),
            None
        );
    }

    #[rstest]
    #[case(KeyCode::Up, Action::MoveSequence(SequenceMove::Previous))]
    #[case(KeyCode::Char('j'), Action::MoveSequence(SequenceMove::Next))]
    #[case(KeyCode::Char('g'), Action::MoveSequence(SequenceMove::First))]
    #[case(KeyCode::Char('G'), Action::MoveSequence(SequenceMove::Last))]
    #[case(KeyCode::Enter, Action::InspectSequenceCodePoint)]
    fn sequence_keys_select_and_inspect_code_points(
        #[case] code: KeyCode,
        #[case] expected: Action,
    ) {
        let state = AppState::with_sequence("AB".to_owned());

        assert_eq!(
            action_for_key(&state, KeyEvent::new(code, KeyModifiers::NONE)),
            Some(expected)
        );
    }

    #[test]
    fn backspace_returns_from_a_sequence_inspector() {
        let mut state = AppState::with_sequence("AB".to_owned());
        crate::app::update(&mut state, Action::InspectSequenceCodePoint);

        assert_eq!(
            action_for_key(
                &state,
                KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE)
            ),
            Some(Action::BackInspector)
        );
    }

    fn browser_state(level: BrowseLevel) -> AppState {
        let mut state = AppState::default();
        crate::app::update(&mut state, Action::OpenBrowser(level));
        state
    }

    fn search_state() -> AppState {
        let mut state = AppState::default();
        crate::app::update(&mut state, Action::OpenSearch);
        state
    }
}
