use termlens::{Key, Screen};

use crate::support::{
    command, footer_contains, press_and_wait, quit, resize_and_wait, selected_list_item, spawn,
    type_and_wait,
};

fn search_open(screen: &Screen) -> bool {
    screen.row_text(0).trim() == "sauva / Search"
        && footer_contains(screen, &["Esc Close", "F1 Help"])
}

fn search_empty(screen: &Screen) -> bool {
    search_open(screen) && screen.contains("Search by name or alias, code point, or character")
}

fn search_query(screen: &Screen, query: &str) -> bool {
    search_open(screen) && screen.row_text(2).contains(query)
}

fn inspector_at(screen: &Screen, code_point: &str) -> bool {
    screen.row_text(0).trim() == "sauva / Inspector"
        && screen.row_text(2).contains(code_point)
        && screen.contains("Identity")
        // The Inspector remains visible behind dialogs; its footer identifies the active context.
        && footer_contains(screen, &["/ Search", "Y Copy..."])
}

#[test]
fn searches_for_a_name_and_opens_the_result_in_the_inspector() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    press_and_wait(&mut terminal, Key::Char('/'), search_empty)?;
    type_and_wait(&mut terminal, "rightwards arrow", |screen| {
        search_query(screen, "rightwards arrow")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        inspector_at(screen, "U+2192") && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn searches_for_a_name_alias_and_explains_the_match() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    press_and_wait(&mut terminal, Key::Char('/'), search_empty)?;
    type_and_wait(&mut terminal, "latin capital letter gha", |screen| {
        search_query(screen, "latin capital letter gha")
            && screen.contains("U+01A2")
            && screen.contains("LATIN CAPITAL LETTER GHA")
            && screen.contains("Matched Alias")
            && screen.contains("correction")
            && screen.contains("LATIN CAPITAL LETTER OI")
    })?;

    press_and_wait(&mut terminal, Key::Enter, |screen| {
        inspector_at(screen, "U+01A2") && screen.contains("LATIN CAPITAL LETTER OI")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn reopens_search_and_corrects_a_query_with_no_results() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    press_and_wait(&mut terminal, Key::Char('/'), search_empty)?;
    terminal.send_str("rightwards arrox")?;
    terminal.snapshot_after(|screen| {
        search_query(screen, "rightwards arrox") && screen.contains("No matching characters")
    })?;

    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        inspector_at(screen, "U+0041") && screen.contains("LATIN CAPITAL LETTER A")
    })?;
    terminal.send(Key::Char('/'))?;
    let reopened = terminal.snapshot_after(|screen| {
        search_query(screen, "rightwards arrox") && screen.contains("No matching characters")
    })?;
    insta::assert_snapshot!(reopened.with_styles());

    terminal.send(Key::Backspace)?;
    terminal.send(Key::Char('w'))?;
    terminal.snapshot_after(|screen| {
        search_query(screen, "rightwards arrow")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;
    terminal.send(Key::Enter)?;
    terminal.snapshot_after(|screen| {
        inspector_at(screen, "U+2192") && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn keeps_the_search_result_selected_across_terminal_resizes() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    press_and_wait(&mut terminal, Key::Char('/'), search_empty)?;
    type_and_wait(&mut terminal, "rightwards arrow", |screen| {
        search_query(screen, "rightwards arrow") && selected_list_item(screen, "U+2192")
    })?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        search_query(screen, "rightwards arrow") && selected_list_item(screen, "U+219B")
    })?;

    let minimum = resize_and_wait(&mut terminal, 60, 16, |screen| {
        search_query(screen, "rightwards arrow") && selected_list_item(screen, "U+219B")
    })?;
    insta::assert_snapshot!(minimum.with_styles());

    resize_and_wait(&mut terminal, 100, 30, |screen| {
        search_query(screen, "rightwards arrow")
            && screen.contains("Selection")
            && selected_list_item(screen, "U+219B")
    })?;
    terminal.send(Key::Enter)?;
    terminal.snapshot_after(|screen| {
        inspector_at(screen, "U+219B") && screen.contains("RIGHTWARDS ARROW WITH STROKE")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn search_help_does_not_edit_the_query_or_lose_the_result() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    press_and_wait(&mut terminal, Key::Char('/'), search_empty)?;
    type_and_wait(&mut terminal, "U+2192", |screen| {
        search_query(screen, "U+2192")
            && screen.contains("1 result")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    terminal.send(Key::F(1))?;
    terminal.snapshot_after(|screen| {
        screen.contains("sauva / Help")
            && screen.contains("Keybindings · Search")
            && screen.contains("Inspect the selected result")
    })?;
    terminal.send(Key::Char('x'))?;
    terminal.send(Key::F(1))?;
    let screen = terminal.snapshot_after(|screen| {
        search_query(screen, "U+2192")
            && screen.contains("1 result")
            && screen.contains("RIGHTWARDS ARROW")
    })?;
    assert!(!screen.contains("U+2192x"), "{screen}");

    terminal.send(Key::Enter)?;
    terminal.snapshot_after(|screen| {
        inspector_at(screen, "U+2192") && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}
