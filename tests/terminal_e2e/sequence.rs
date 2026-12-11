use termlens::{Key, Screen};

use crate::support::{
    command, help_for, press_and_wait, quit, selected_sequence_point, spawn, type_and_wait, view_is,
};

fn sequence_selected(screen: &Screen, position: usize, code_point: &str) -> bool {
    view_is(screen, "Sequence") && selected_sequence_point(screen, position, code_point)
}

fn sequence_inspector(screen: &Screen, position: &str) -> bool {
    view_is(screen, "Sequence / Inspector")
        && screen.row_text(2).contains(&format!(" · {position}"))
}

#[test]
fn sequence_group_keys_skip_cluster_members_and_preserve_selection_across_inspection()
-> termlens::Result<()> {
    let mut terminal = spawn(command().args(["A\u{0301}👩‍💻B"]))?;
    terminal.wait_until(|screen| sequence_selected(screen, 1, "U+0041"))?;
    press_and_wait(&mut terminal, Key::Char('j'), |screen| {
        sequence_selected(screen, 2, "U+0301")
    })?;
    press_and_wait(&mut terminal, Key::Char(']'), |screen| {
        sequence_selected(screen, 3, "U+1F469")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        sequence_inspector(screen, "3/6")
    })?;
    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        sequence_selected(screen, 3, "U+1F469")
    })?;
    press_and_wait(&mut terminal, Key::Char(']'), |screen| {
        sequence_selected(screen, 6, "U+0042")
    })?;
    press_and_wait(&mut terminal, Key::Char('['), |screen| {
        sequence_selected(screen, 3, "U+1F469")
    })?;
    press_and_wait(&mut terminal, Key::Char('j'), |screen| {
        sequence_selected(screen, 4, "U+200D")
    })?;
    press_and_wait(&mut terminal, Key::Char('['), |screen| {
        sequence_selected(screen, 1, "U+0041")
    })?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Sequence")
            && screen.contains("Select the first code point of the next grapheme")
    })?;
    terminal.send(Key::F(1))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn inspects_a_text_sequence_and_preserves_its_position_across_search() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["A→B"]))?;
    terminal.snapshot_after(|screen| {
        view_is(screen, "Sequence")
            && screen.contains("3 code points")
            && screen.contains("U+0041")
            && screen.contains("U+2192")
            && screen.contains("U+0042")
    })?;

    terminal.send(Key::Down)?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        sequence_inspector(screen, "2/3")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    press_and_wait(&mut terminal, Key::Char('/'), |screen| {
        view_is(screen, "Search") && screen.contains("Search by name or alias")
    })?;
    type_and_wait(&mut terminal, "Ω", |screen| {
        view_is(screen, "Search")
            && screen.contains("U+03A9")
            && screen.contains("GREEK CAPITAL LETTER OMEGA")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        sequence_inspector(screen, "2/3")
            && screen.contains("U+03A9")
            && screen.contains("GREEK CAPITAL LETTER OMEGA")
    })?;

    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        view_is(screen, "Sequence") && screen.contains("3 code points")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        sequence_inspector(screen, "2/3")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}
