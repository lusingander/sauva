use termlens::{Color, Key};

use crate::support::{TestFiles, command, quit, resize_and_wait, selected_sequence_point, spawn};

#[test]
fn normalization_group_keys_follow_result_clusters_and_update_the_original_highlight()
-> termlens::Result<()> {
    let mut terminal = spawn(command().args(["ﬃ👩‍💻B"]))?;
    terminal.wait_until(|screen| screen.contains("5 code points"))?;
    terminal.send(Key::Char('n'))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| screen.contains("NFKC Result"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0066"))?;
    for (position, code_point) in [(2, "U+0066"), (3, "U+0069")] {
        terminal.send(Key::Char(']'))?;
        let screen = terminal
            .snapshot_after(|screen| selected_sequence_point(screen, position, code_point))?;
        assert_eq!(screen.cell(3, 6).unwrap().style().bg, Color::Indexed(6));
    }
    terminal.send(Key::Char(']'))?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 4, "U+1F469"))?;
    assert_ne!(screen.cell(3, 6).unwrap().style().bg, Color::Indexed(6));
    assert_eq!(screen.cell(4, 6).unwrap().style().bg, Color::Indexed(6));
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 5, "U+200D"))?;
    terminal.send(Key::Char('['))?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 3, "U+0069"))?;
    assert_eq!(screen.cell(3, 6).unwrap().style().bg, Color::Indexed(6));
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Normalization Result")
            && screen.contains("Select the first code point of the next grapheme")
    })?;
    terminal.send(Key::F(1))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_comparison_highlights_changes_and_preserves_navigation() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["A\u{0301} ①👩‍💻"]))?;
    terminal.wait_until(|screen| screen.contains("7 code points"))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Char('n'))?;
    terminal.wait_until(|screen| {
        screen.contains("NFC Result") && screen.contains("1 changed region")
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| {
        screen.contains("NFD Result") && screen.contains("Same as Original")
    })?;
    terminal.send(Key::Down)?;
    let screen = terminal.snapshot_after(|screen| {
        screen.contains("NFKC Result") && screen.contains("2 changed regions")
    })?;
    // vt100 measures emoji scalars separately, so this snapshot is for layout
    // and styles. TestBackend snapshots verify the complete ZWJ cluster.
    insta::assert_snapshot!(screen.with_styles());
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Sequence / NFKC Result") && screen.contains("6 code points")
    })?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("NFKC Result / Inspector")
            && screen.row_text(2).contains(" · 3/6")
            && screen.contains("DIGIT ONE")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+0031"))?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.contains("Sequence / Normalization") && screen.contains("NFKC Result")
    })?;
    terminal.send(Key::Enter)?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("NFKC Result / Inspector")
            && screen.row_text(2).contains(" · 3/6")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+0031"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("7 code points"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/7")
            && screen.contains("COMBINING ACUTE ACCENT")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_fits_the_minimum_terminal_and_opens_single_point_results() -> termlens::Result<()>
{
    let mut terminal = spawn(
        command()
            .size(60, 16)
            .answer_queries(false)
            .args(["A\u{0301}"]),
    )?;
    terminal.wait_until(|screen| screen.contains("2 code points"))?;
    terminal.send(Key::Char('n'))?;
    let screen = terminal
        .snapshot_after(|screen| screen.contains("NFC Result") && screen.contains("U+00C1"))?;
    insta::assert_snapshot!(screen.with_styles());
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Sequence / NFC Result") && screen.contains("1 CP · 1 GC")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("NFC Result / Inspector")
            && screen.row_text(2).contains(" · 1/1")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+00C1"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("2 code points"))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_respects_custom_keys_colors_and_contextual_help() -> termlens::Result<()> {
    let files = TestFiles::new(
        r#"
        [color.difference]
        fg = "white"
        bg = "magenta"
        [keybindings.global]
        help = ["f2"]
        [keybindings.sequence]
        normalize = ["a"]
        [keybindings.normalization]
        move_down = ["l"]
        activate = ["i"]
        [keybindings.normalization_result]
        back = ["b"]
    "#,
    )?;
    let mut terminal = spawn(files.command().args(["A\u{0301} ①"]))?;
    terminal.wait_until(|screen| screen.contains("4 code points"))?;
    terminal.send(Key::Char('a'))?;
    let screen = terminal.snapshot_after(|screen| screen.contains("NFC Result"))?;
    assert_eq!(screen.cell(3, 2).unwrap().style().bg, Color::Indexed(5));
    assert_eq!(screen.cell(3, 2).unwrap().style().fg, Color::Indexed(15));
    terminal.send(Key::Char('l'))?;
    terminal.wait_until(|screen| screen.contains("NFD Result"))?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Normalization")
            && screen.contains("Copy the exact normalized text")
    })?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| screen.contains("NFD Result"))?;
    terminal.send(Key::Char('i'))?;
    terminal.wait_until(|screen| screen.contains("Sequence / NFD Result"))?;
    terminal.send(Key::Char('b'))?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_reference_scrolls_on_jumps_and_resizes_without_moving_the_original_selection()
-> termlens::Result<()> {
    let source = "ﬃ".repeat(50);
    let mut terminal = spawn(command().size(100, 16).args([source.as_str()]))?;
    terminal.wait_until(|screen| screen.contains("50 code points"))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Char('n'))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| screen.contains("NFKC Result"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| screen.contains("Sequence / NFKC Result"))?;
    terminal.send(Key::Char('G'))?;
    let screen =
        terminal.snapshot_after(|screen| selected_sequence_point(screen, 150, "U+0069"))?;
    assert_eq!(screen.cell(13, 7).unwrap().style().bg, Color::Indexed(6));
    let screen = resize_and_wait(&mut terminal, 60, 16, |screen| {
        // The compact counts appear only after the app redraws at this width.
        selected_sequence_point(screen, 150, "U+0069") && screen.contains("150 CP · 150 GC")
    })?;
    assert_eq!(screen.cell(13, 7).unwrap().style().bg, Color::Indexed(6));
    insta::assert_snapshot!(screen.with_styles());
    terminal.send(Key::Char('g'))?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 1, "U+0066"))?;
    assert_eq!(screen.cell(3, 7).unwrap().style().bg, Color::Indexed(6));
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+FB03"))?;
    quit(&mut terminal)?;
    Ok(())
}
