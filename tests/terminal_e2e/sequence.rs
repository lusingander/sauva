use termlens::Key;

use crate::support::{command, quit, selected_sequence_point, spawn};

#[test]
fn sequence_group_keys_skip_cluster_members_and_preserve_selection_across_inspection()
-> termlens::Result<()> {
    let mut terminal = spawn(command().args(["A\u{0301}👩‍💻B"]))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 2, "U+0301"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+1F469"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector") && screen.row_text(2).contains(" · 3/6")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+1F469"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 6, "U+0042"))?;
    terminal.send(Key::Char('['))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+1F469"))?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 4, "U+200D"))?;
    terminal.send(Key::Char('['))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::F(1))?;
    terminal
        .wait_until(|screen| screen.contains("Select the first code point of the next grapheme"))?;
    terminal.send(Key::F(1))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn inspects_a_text_sequence_and_preserves_its_position_across_search() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["A→B"]))?;
    terminal.snapshot_after(|screen| {
        screen.contains("3 code points")
            && screen.contains("U+0041")
            && screen.contains("U+2192")
            && screen.contains("U+0042")
    })?;

    terminal.send(Key::Down)?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/3")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.contains("Search by name or alias"))?;
    terminal.send_str("Ω")?;
    terminal.wait_until(|screen| {
        screen.contains("U+03A9") && screen.contains("GREEK CAPITAL LETTER OMEGA")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/3")
            && screen.contains("U+03A9")
            && screen.contains("GREEK CAPITAL LETTER OMEGA")
    })?;

    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| screen.contains("3 code points"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/3")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}
