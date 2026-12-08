use std::{collections::BTreeMap, ops::Range};

use tui_input::{Input, InputRequest};

use crate::{
    unicode::{
        CodePoint, CodePointNotationError, NameAlias, UnicodeDatabase, parse_code_point_notation,
    },
    viewport::ListViewport,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMove {
    Previous,
    Next,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchDirectMatchKind {
    CodePointNotation,
    LiteralCharacter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SearchNameMatchKind {
    Exact,
    Prefix,
    Word,
    Substring,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchAliasMatch {
    alias: NameAlias,
    kind: SearchNameMatchKind,
}

impl SearchAliasMatch {
    const fn new(alias: NameAlias, kind: SearchNameMatchKind) -> Self {
        Self { alias, kind }
    }

    pub const fn alias(self) -> NameAlias {
        self.alias
    }

    pub const fn kind(self) -> SearchNameMatchKind {
        self.kind
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchResult {
    code_point: CodePoint,
    direct_match: Option<SearchDirectMatchKind>,
    name_match: Option<SearchNameMatchKind>,
    alias_match: Option<SearchAliasMatch>,
}

impl SearchResult {
    const fn new(
        code_point: CodePoint,
        direct_match: Option<SearchDirectMatchKind>,
        name_match: Option<SearchNameMatchKind>,
        alias_match: Option<SearchAliasMatch>,
    ) -> Self {
        Self {
            code_point,
            direct_match,
            name_match,
            alias_match,
        }
    }

    #[cfg(test)]
    pub const fn new_for_test(
        code_point: CodePoint,
        direct_match: Option<SearchDirectMatchKind>,
        name_match: Option<SearchNameMatchKind>,
        alias_match: Option<SearchAliasMatch>,
    ) -> Self {
        Self::new(code_point, direct_match, name_match, alias_match)
    }

    pub const fn code_point(self) -> CodePoint {
        self.code_point
    }

    pub const fn direct_match(self) -> Option<SearchDirectMatchKind> {
        self.direct_match
    }

    pub const fn name_match(self) -> Option<SearchNameMatchKind> {
        self.name_match
    }

    pub const fn alias_match(self) -> Option<SearchAliasMatch> {
        self.alias_match
    }

    pub fn preferred_alias_match(self) -> Option<SearchAliasMatch> {
        match (self.name_match, self.alias_match()) {
            (Some(name), Some(alias)) if name <= alias.kind() => None,
            (_, alias) => alias,
        }
    }

    fn sort_key(self) -> (u8, SearchNameMatchKind, u8, CodePoint) {
        if self.direct_match.is_some() {
            return (0, SearchNameMatchKind::Exact, 0, self.code_point);
        }

        match (self.name_match, self.alias_match()) {
            (Some(name), Some(alias)) if name <= alias.kind() => (1, name, 0, self.code_point),
            (_, Some(alias)) => (1, alias.kind(), 1, self.code_point),
            (Some(name), None) => (1, name, 0, self.code_point),
            (None, None) => unreachable!("a non-direct result has a name or alias match"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SearchOutcome {
    #[default]
    Empty,
    Results {
        name_query: Option<String>,
        results: Vec<SearchResult>,
    },
    InvalidNotation(CodePointNotationError),
}

impl SearchOutcome {
    pub fn results(&self) -> &[SearchResult] {
        match self {
            Self::Results { results, .. } => results,
            Self::Empty | Self::InvalidNotation(_) => &[],
        }
    }

    pub fn name_query(&self) -> Option<&str> {
        match self {
            Self::Results { name_query, .. } => name_query.as_deref(),
            Self::Empty | Self::InvalidNotation(_) => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SearchState {
    input: Input,
    outcome: SearchOutcome,
    selected_index: Option<usize>,
    viewport: ListViewport,
}

impl SearchState {
    pub const fn input(&self) -> &Input {
        &self.input
    }

    pub const fn outcome(&self) -> &SearchOutcome {
        &self.outcome
    }

    pub const fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn selected_result(&self) -> Option<SearchResult> {
        self.selected_index
            .and_then(|index| self.outcome.results().get(index))
            .copied()
    }

    pub fn visible_result_range(&self) -> Range<usize> {
        self.viewport.visible_range(self.outcome.results().len())
    }

    pub fn edit(&mut self, request: InputRequest) {
        let value_changed = self
            .input
            .handle(request)
            .is_some_and(|change| change.value);
        if !value_changed {
            return;
        }

        self.outcome = search(self.input.value());
        self.selected_index = (!self.outcome.results().is_empty()).then_some(0);
        self.viewport
            .ensure_visible(0, self.outcome.results().len());
    }

    pub fn move_selection(&mut self, movement: SearchMove) -> bool {
        let Some(selected) = self.selected_index else {
            return false;
        };
        let item_count = self.outcome.results().len();
        let next = match movement {
            SearchMove::Previous => selected.saturating_sub(1),
            SearchMove::Next => (selected + 1).min(item_count - 1),
        };
        if next == selected {
            return false;
        }

        self.selected_index = Some(next);
        self.viewport.ensure_visible(next, item_count);
        true
    }

    pub fn resize_viewport(&mut self, height: usize) {
        self.viewport.resize(
            height,
            self.selected_index.unwrap_or(0),
            self.outcome.results().len(),
        );
    }
}

pub fn search(input: &str) -> SearchOutcome {
    let query = input.trim_matches(|character: char| character.is_ascii_whitespace());
    if query.is_empty() {
        return SearchOutcome::Empty;
    }

    if has_code_point_prefix(query) {
        return exact_notation_result(query);
    }

    let mut characters = query.chars();
    if let (Some(character), None) = (characters.next(), characters.next()) {
        return exact_result(
            SearchDirectMatchKind::LiteralCharacter,
            CodePoint::from(character),
        );
    }

    if is_bare_code_point_notation(query) {
        return combined_notation_and_name_results(query);
    }

    primary_name_results(query)
}

fn has_code_point_prefix(query: &str) -> bool {
    query.starts_with("U+") || query.starts_with("u+")
}

fn is_bare_code_point_notation(query: &str) -> bool {
    (4..=6).contains(&query.len()) && query.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn exact_notation_result(query: &str) -> SearchOutcome {
    match parse_code_point_notation(query) {
        Ok(code_point) => exact_result(SearchDirectMatchKind::CodePointNotation, code_point),
        Err(error) => SearchOutcome::InvalidNotation(error),
    }
}

fn exact_result(direct_match: SearchDirectMatchKind, code_point: CodePoint) -> SearchOutcome {
    SearchOutcome::Results {
        name_query: None,
        results: vec![SearchResult::new(
            code_point,
            Some(direct_match),
            None,
            None,
        )],
    }
}

fn primary_name_results(query: &str) -> SearchOutcome {
    combined_name_results(query, None)
}

fn combined_notation_and_name_results(query: &str) -> SearchOutcome {
    match parse_code_point_notation(query) {
        Ok(code_point) => combined_name_results(
            query,
            Some((code_point, SearchDirectMatchKind::CodePointNotation)),
        ),
        Err(error) => SearchOutcome::InvalidNotation(error),
    }
}

fn combined_name_results(
    query: &str,
    direct_result: Option<(CodePoint, SearchDirectMatchKind)>,
) -> SearchOutcome {
    let query = normalize_name_query(query);
    let mut matches = BTreeMap::new();
    if let Some((code_point, direct_match)) = direct_result {
        matches.insert(
            code_point,
            SearchResult::new(code_point, Some(direct_match), None, None),
        );
    }

    for (code_point, name) in UnicodeDatabase::primary_names() {
        let Some(name_match) = name_match_kind(name, &query) else {
            continue;
        };

        matches
            .entry(code_point)
            .or_insert_with(|| SearchResult::new(code_point, None, None, None))
            .name_match = Some(name_match);
    }

    for (code_point, alias) in UnicodeDatabase::name_aliases() {
        let Some(kind) = name_match_kind(alias.name(), &query) else {
            continue;
        };
        let result = matches
            .entry(code_point)
            .or_insert_with(|| SearchResult::new(code_point, None, None, None));
        if result.alias_match.is_none_or(|current| kind < current.kind) {
            result.alias_match = Some(SearchAliasMatch::new(alias, kind));
        }
    }

    let mut results = matches.into_values().collect::<Vec<_>>();
    results.sort_by_key(|result| result.sort_key());

    SearchOutcome::Results {
        name_query: Some(query),
        results,
    }
}

fn normalize_name_query(query: &str) -> String {
    let mut normalized = String::with_capacity(query.len());
    for word in query.split_ascii_whitespace() {
        if !normalized.is_empty() {
            normalized.push(' ');
        }
        normalized.push_str(word);
    }
    normalized.make_ascii_uppercase();
    normalized
}

fn name_match_kind(name: &str, query: &str) -> Option<SearchNameMatchKind> {
    if name == query {
        Some(SearchNameMatchKind::Exact)
    } else if name.starts_with(query) {
        Some(SearchNameMatchKind::Prefix)
    } else if name.contains(query) {
        let word_match = name.match_indices([' ', '-']).any(|(index, _)| {
            name[index + 1..]
                .strip_prefix(query)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '-']))
        });
        Some(if word_match {
            SearchNameMatchKind::Word
        } else {
            SearchNameMatchKind::Substring
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::exact("CAT", "CAT", Some(SearchNameMatchKind::Exact))]
    #[case::prefix_word("CAT FACE", "CAT", Some(SearchNameMatchKind::Prefix))]
    #[case::prefix_partial_word(
        "ARROWHEAD-SHAPED POINTER",
        "ARROW",
        Some(SearchNameMatchKind::Prefix)
    )]
    #[case::spaces("CRYING CAT FACE", "CAT", Some(SearchNameMatchKind::Word))]
    #[case::hyphens("NON-BREAKING-HYPHEN", "BREAKING", Some(SearchNameMatchKind::Word))]
    #[case::space_and_hyphen("BLACK HEART-SHAPED EYES", "HEART", Some(SearchNameMatchKind::Word))]
    #[case::hyphen_and_space(
        "ZERO WIDTH NON-JOINER TEST",
        "JOINER",
        Some(SearchNameMatchKind::Word)
    )]
    #[case::space_and_end("YI SYLLABLE CAT", "CAT", Some(SearchNameMatchKind::Word))]
    #[case::hyphen_and_end("ZERO WIDTH NON-JOINER", "JOINER", Some(SearchNameMatchKind::Word))]
    #[case::phrase(
        "COMBINING RIGHTWARDS ARROW ABOVE",
        "RIGHTWARDS ARROW",
        Some(SearchNameMatchKind::Word)
    )]
    #[case::later_word("BOBCAT CAT FACE", "CAT", Some(SearchNameMatchKind::Word))]
    #[case::overlapping_phrase("BOBCAT-CAT-CAT", "CAT-CAT", Some(SearchNameMatchKind::Word))]
    #[case::within_word("MULTIPLICATION SIGN", "CAT", Some(SearchNameMatchKind::Substring))]
    #[case::left_boundary_only(
        "MODIFIER LETTER LEFT ARROWHEAD",
        "ARROW",
        Some(SearchNameMatchKind::Substring)
    )]
    #[case::right_boundary_only("BOBCAT FACE", "CAT", Some(SearchNameMatchKind::Substring))]
    #[case::punctuation("CRYING(CAT)FACE", "CAT", Some(SearchNameMatchKind::Substring))]
    #[case::no_match("DOG FACE", "CAT", None)]
    fn classifies_name_matches(
        #[case] name: &str,
        #[case] query: &str,
        #[case] expected: Option<SearchNameMatchKind>,
    ) {
        assert_eq!(name_match_kind(name, query), expected);
    }

    #[rstest]
    #[case("A", 0x0041)]
    #[case("1", 0x0031)]
    #[case("→", 0x2192)]
    #[case("あ", 0x3042)]
    fn keeps_single_characters_as_literal_only(
        #[case] input: &str,
        #[case] expected_code_point: u32,
    ) {
        let SearchOutcome::Results {
            name_query,
            results,
        } = search(input)
        else {
            panic!("expected literal search results");
        };

        assert_eq!(name_query, None);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].code_point().value(), expected_code_point);
        assert_eq!(
            results[0].direct_match(),
            Some(SearchDirectMatchKind::LiteralCharacter)
        );
        assert_eq!(results[0].name_match(), None);
    }

    #[rstest]
    #[case("U+0041", 0x0041)]
    #[case("u+1f600", 0x1f600)]
    #[case("U+D800", 0xd800)]
    fn keeps_explicit_notation_as_a_direct_result(
        #[case] input: &str,
        #[case] expected_code_point: u32,
    ) {
        let SearchOutcome::Results {
            name_query,
            results,
        } = search(input)
        else {
            panic!("expected notation search results");
        };

        assert_eq!(name_query, None);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].code_point().value(), expected_code_point);
        assert_eq!(
            results[0].direct_match(),
            Some(SearchDirectMatchKind::CodePointNotation)
        );
        assert_eq!(results[0].name_match(), None);
    }

    #[rstest]
    #[case("0041", 0x0041)]
    #[case("2192", 0x2192)]
    #[case("FACE", 0xface)]
    fn prioritizes_valid_bare_notation_and_keeps_name_matches(
        #[case] input: &str,
        #[case] expected_code_point: u32,
    ) {
        let SearchOutcome::Results {
            name_query,
            results,
        } = search(input)
        else {
            panic!("expected combined search results");
        };

        assert_eq!(name_query.as_deref(), Some(input));
        assert_eq!(results[0].code_point().value(), expected_code_point);
        assert_eq!(
            results[0].direct_match(),
            Some(SearchDirectMatchKind::CodePointNotation)
        );
        assert!(
            results
                .iter()
                .skip(1)
                .any(|result| result.name_match().is_some())
        );
    }

    #[rstest]
    #[case("AB")]
    #[case("123")]
    #[case("0000041")]
    #[case("latin capital letter a")]
    fn classifies_other_multi_character_queries_as_primary_names(#[case] input: &str) {
        let expected_query = normalize_name_query(input);
        let SearchOutcome::Results { name_query, .. } = search(input) else {
            panic!("expected primary name results");
        };

        assert_eq!(name_query.as_deref(), Some(expected_query.as_str()));
    }

    #[rstest]
    #[case("")]
    #[case(" ")]
    #[case("\t\r\n")]
    fn distinguishes_empty_queries(#[case] input: &str) {
        assert_eq!(search(input), SearchOutcome::Empty);
    }

    #[rustfmt::skip]
    #[rstest]
    #[case(
        "U+",
        CodePointNotationError::InvalidFormat
    )]
    #[case(
        "U+G",
        CodePointNotationError::InvalidFormat
    )]
    #[case(
        "U+110000",
        CodePointNotationError::OutOfRange { value: 0x11_0000 }
    )]
    #[case(
        "110000",
        CodePointNotationError::OutOfRange { value: 0x11_0000 }
    )]
    fn explicit_and_bare_notation_errors_do_not_fall_back_to_name_search(
        #[case] input: &str,
        #[case] expected: CodePointNotationError,
    ) {
        assert_eq!(search(input), SearchOutcome::InvalidNotation(expected));
    }

    #[test]
    fn normalizes_ascii_case_and_internal_whitespace_for_name_search() {
        let SearchOutcome::Results {
            name_query,
            results,
        } = search(" \tlatin   capital letter a\r\n")
        else {
            panic!("expected primary name results");
        };

        assert_eq!(name_query.as_deref(), Some("LATIN CAPITAL LETTER A"));
        assert_eq!(results[0].code_point().value(), 0x0041);
        assert_eq!(results[0].direct_match(), None);
        assert_eq!(results[0].name_match(), Some(SearchNameMatchKind::Exact));
    }

    #[rustfmt::skip]
    #[rstest]
    #[case("NULL", 0x0000, "NULL", crate::unicode::NameAliasType::Control)]
    #[case("NUL", 0x0000, "NUL", crate::unicode::NameAliasType::Abbreviation)]
    #[case("BOM", 0xfeff, "BOM", crate::unicode::NameAliasType::Abbreviation)]
    #[case("BYTE ORDER MARK", 0xfeff, "BYTE ORDER MARK", crate::unicode::NameAliasType::Alternate)]
    #[case("LATIN CAPITAL LETTER GHA", 0x01a2, "LATIN CAPITAL LETTER GHA", crate::unicode::NameAliasType::Correction)]
    fn finds_exact_name_aliases(
        #[case] query: &str,
        #[case] expected_code_point: u32,
        #[case] expected_alias: &str,
        #[case] expected_type: crate::unicode::NameAliasType,
    ) {
        let SearchOutcome::Results { results, .. } = search(query) else {
            panic!("expected name alias results");
        };

        let result = results[0];
        let alias_match = result.preferred_alias_match().unwrap();
        assert_eq!(result.code_point().value(), expected_code_point);
        assert_eq!(alias_match.alias().name(), expected_alias);
        assert_eq!(alias_match.alias().kind(), expected_type);
        assert_eq!(alias_match.kind(), SearchNameMatchKind::Exact);
    }

    #[test]
    fn chooses_the_best_matching_alias_and_deduplicates_code_points() {
        let SearchOutcome::Results { results, .. } = search("line") else {
            panic!("expected name alias results");
        };

        let line_feed = results
            .iter()
            .find(|result| result.code_point().value() == 0x000a)
            .copied()
            .unwrap();
        let alias_match = line_feed.alias_match().unwrap();
        assert_eq!(alias_match.alias().name(), "LINE FEED");
        assert_eq!(alias_match.kind(), SearchNameMatchKind::Prefix);
        assert_eq!(
            results
                .iter()
                .filter(|result| result.code_point().value() == 0x000a)
                .count(),
            1
        );
    }

    #[test]
    fn prefers_a_primary_name_when_it_ties_an_alias() {
        let SearchOutcome::Results { results, .. } = search("latin") else {
            panic!("expected name results");
        };

        let result = results
            .iter()
            .find(|result| result.code_point().value() == 0x01a2)
            .copied()
            .unwrap();
        assert_eq!(result.name_match(), Some(SearchNameMatchKind::Prefix));
        assert_eq!(
            result.alias_match().unwrap().kind(),
            SearchNameMatchKind::Prefix
        );
        assert_eq!(result.preferred_alias_match(), None);
    }

    #[rstest]
    #[case("cat", &[
        ("CAT", SearchNameMatchKind::Exact),
        ("CAT FACE", SearchNameMatchKind::Prefix),
        ("CAT FACE WITH TEARS OF JOY", SearchNameMatchKind::Prefix),
        ("GRINNING CAT FACE WITH SMILING EYES", SearchNameMatchKind::Word),
        ("CRYING CAT FACE", SearchNameMatchKind::Word),
        ("FEMININE ORDINAL INDICATOR", SearchNameMatchKind::Substring),
        ("MULTIPLICATION SIGN", SearchNameMatchKind::Substring),
    ])]
    #[case("line", &[
        ("LINE SEPARATOR", SearchNameMatchKind::Prefix),
        ("LINEAR B SYLLABLE B008 A", SearchNameMatchKind::Prefix),
        ("LINE FEED", SearchNameMatchKind::Prefix),
        ("LINE TABULATION", SearchNameMatchKind::Prefix),
        ("LOW LINE", SearchNameMatchKind::Word),
        ("DOUBLE LOW LINE", SearchNameMatchKind::Word),
        ("NEXT LINE", SearchNameMatchKind::Word),
        ("SYRIAC SUPRALINEAR COLON SKEWED LEFT", SearchNameMatchKind::Substring),
    ])]
    fn orders_results_by_exact_prefix_word_then_substring(
        #[case] query: &str,
        #[case] expected: &[(&str, SearchNameMatchKind)],
    ) {
        let outcome = search(query);
        let actual = outcome
            .results()
            .iter()
            .filter_map(|result| {
                let (name, kind) = match result.preferred_alias_match() {
                    Some(alias_match) => (alias_match.alias().name(), alias_match.kind()),
                    None => (
                        UnicodeDatabase::primary_name_or_fallback(result.code_point()),
                        result.name_match().unwrap(),
                    ),
                };
                expected
                    .iter()
                    .any(|&(expected_name, _)| name == expected_name)
                    .then_some((name, kind))
            })
            .collect::<Vec<_>>();

        assert_eq!(actual, expected);
    }

    #[test]
    fn combines_duplicate_direct_and_name_matches_into_one_result() {
        let SearchOutcome::Results { results, .. } = search("face") else {
            panic!("expected combined search results");
        };

        assert_eq!(results[0].code_point().value(), 0xface);
        assert_eq!(
            results[0].direct_match(),
            Some(SearchDirectMatchKind::CodePointNotation)
        );
        assert_eq!(results[0].name_match(), Some(SearchNameMatchKind::Word));
        assert_eq!(
            results
                .iter()
                .filter(|result| result.code_point().value() == 0xface)
                .count(),
            1
        );
    }

    #[test]
    fn returns_an_empty_result_list_for_an_unknown_name_or_alias() {
        let SearchOutcome::Results {
            name_query,
            results,
        } = search("not a unicode name")
        else {
            panic!("expected primary name results");
        };

        assert_eq!(name_query.as_deref(), Some("NOT A UNICODE NAME"));
        assert!(results.is_empty());
    }

    #[test]
    fn search_state_starts_empty_without_a_selection() {
        let state = SearchState::default();

        assert_eq!(state.input().value(), "");
        assert_eq!(state.outcome(), &SearchOutcome::Empty);
        assert_eq!(state.selected_index(), None);
        assert_eq!(state.selected_result(), None);
    }

    #[test]
    fn editing_a_query_refreshes_results_and_selects_the_first() {
        let mut state = SearchState::default();

        state.edit(InputRequest::InsertChar('→'));

        assert_eq!(state.input().value(), "→");
        assert_eq!(state.selected_index(), Some(0));
        assert_eq!(
            state.selected_result().unwrap().code_point().value(),
            0x2192
        );
    }

    #[test]
    fn selection_movement_stops_at_result_boundaries_and_updates_the_viewport() {
        let mut state = search_state_with_query("rightwards arrow");
        state.resize_viewport(2);

        assert!(!state.move_selection(SearchMove::Previous));
        assert!(state.move_selection(SearchMove::Next));
        assert!(state.move_selection(SearchMove::Next));
        assert_eq!(state.selected_index(), Some(2));
        assert_eq!(state.visible_result_range(), 1..3);

        while state.move_selection(SearchMove::Next) {}
        let last = state.selected_index().unwrap();
        assert_eq!(last, state.outcome().results().len() - 1);
        assert!(!state.move_selection(SearchMove::Next));
    }

    #[test]
    fn changing_the_query_resets_selection_and_viewport_but_cursor_movement_does_not() {
        let mut state = search_state_with_query("arrow");
        state.resize_viewport(2);
        state.move_selection(SearchMove::Next);
        state.move_selection(SearchMove::Next);
        let selected = state.selected_result();

        state.edit(InputRequest::GoToPrevChar);
        assert_eq!(state.selected_result(), selected);
        assert_eq!(state.visible_result_range(), 1..3);

        state.edit(InputRequest::GoToEnd);
        state.edit(InputRequest::InsertChar(' '));
        assert_eq!(state.selected_index(), Some(0));
        assert_eq!(state.visible_result_range().start, 0);
    }

    #[test]
    fn a_query_without_results_clears_the_result_selection() {
        let state = search_state_with_query("not a unicode name");

        assert!(state.outcome().results().is_empty());
        assert_eq!(state.selected_index(), None);
        assert_eq!(state.selected_result(), None);
    }

    fn search_state_with_query(query: &str) -> SearchState {
        let mut state = SearchState::default();
        for character in query.chars() {
            state.edit(InputRequest::InsertChar(character));
        }
        state
    }
}
