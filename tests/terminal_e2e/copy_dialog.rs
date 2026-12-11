use rstest::rstest;
use termlens::{Key, Screen};

use crate::support::{
    TestFiles, command, footer_contains, help_for, normalization_form, press_and_wait, quit,
    resize_and_wait, selected_sequence_point, spawn, view_is,
};

fn copy_preview(screen: &Screen, value: &str) -> bool {
    screen.contains("┌ Copy ") && screen.contains(&format!("Preview  {value}"))
}

fn copy_target(screen: &Screen, target: &str) -> bool {
    screen.contains("┌ Copy ") && screen.contains(&format!("Target   {target}"))
}

#[test]
fn sequence_copy_dialog_preserves_source_and_candidate_across_help_and_resize()
-> termlens::Result<()> {
    let mut terminal = spawn(command().args(["A\u{0301}👩‍💻B"]))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        selected_sequence_point(screen, 2, "U+0301")
    })?;
    press_and_wait(&mut terminal, Key::Char('Y'), |screen| {
        copy_preview(screen, "◌\u{0301}")
    })?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        copy_preview(screen, "A\u{0301}")
    })?;
    press_and_wait(&mut terminal, Key::Char('l'), |screen| {
        copy_preview(screen, r#""A\u0301""#)
    })?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Copy Dialog")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        help_for(screen, "Copy Dialog") && footer_contains(screen, &["F1 Close"])
    })?;
    terminal.send(Key::Esc)?;
    let screen = terminal.snapshot_after(|screen| copy_preview(screen, r#""A\u0301""#))?;
    insta::assert_snapshot!(screen.with_styles());

    press_and_wait(&mut terminal, Key::Char('G'), |screen| {
        copy_preview(screen, r#""A\u0301\uD83D"#)
    })?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        copy_preview(screen, r#""A\u0301\uD83D"#)
            && footer_contains(screen, &["Enter Copy", "F1 Help"])
    })?;
    // The source header is also visible behind the dialog. Its footer confirms
    // that Esc was handled before the next character can form an Alt chord.
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        selected_sequence_point(screen, 2, "U+0301") && footer_contains(screen, &["Y Copy..."])
    })?;
    press_and_wait(&mut terminal, Key::Char('Y'), |screen| {
        copy_preview(screen, "◌\u{0301}")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        selected_sequence_point(screen, 2, "U+0301") && footer_contains(screen, &["Y Copy..."])
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalized_copy_dialog_uses_result_text_and_custom_bindings() -> termlens::Result<()> {
    let files = TestFiles::new(
        r#"
            [keybindings.normalization_result]
            open_copy_dialog = ["C"]

            [keybindings.copy_dialog]
            move_down = ["l"]
            move_right = ["f"]
            activate = ["y"]
            close = ["x"]
        "#,
    )?;
    let mut terminal = spawn(files.command().size(60, 16).args(["A\u{0301}ﬃ"]))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::Char('n'))?;
    terminal.send(Key::Down)?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        normalization_form(screen, "NFKC")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        selected_sequence_point(screen, 1, "U+00C1")
    })?;
    terminal.send(Key::Down)?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 2, "U+0066"))?;
    assert!(screen.contains("C Copy..."), "{screen}");
    press_and_wait(&mut terminal, Key::Char('C'), |screen| {
        copy_preview(screen, "f")
    })?;
    terminal.send(Key::Char('l'))?;
    terminal.send(Key::Char('l'))?;
    let screen = terminal.snapshot_after(|screen| copy_preview(screen, "Áffi"))?;
    assert!(screen.contains("y Copy"), "{screen}");
    assert!(screen.contains("x Cancel"), "{screen}");
    press_and_wait(&mut terminal, Key::Char('f'), |screen| {
        copy_preview(screen, r#""\u00C1ffi""#)
    })?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        copy_preview(screen, r#""\u00C1ffi""#) && footer_contains(screen, &["y Copy", "F1 Help"])
    })?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Copy Dialog") && screen.contains("Copy the selected target and format")
    })?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        copy_preview(screen, r#""\u00C1ffi""#)
    })?;
    press_and_wait(&mut terminal, Key::Char('x'), |screen| {
        selected_sequence_point(screen, 2, "U+0066") && footer_contains(screen, &["C Copy..."])
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        view_is(screen, "Sequence / Normalization")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        selected_sequence_point(screen, 1, "U+0041")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[rstest]
#[case::scalar("U+1F600", false)]
#[case::surrogate("U+D800", true)]
fn inspector_copy_dialog_uses_fixed_scope_and_available_formats(
    #[case] input: &str,
    #[case] surrogate: bool,
) -> termlens::Result<()> {
    let mut terminal = spawn(command().size(60, 16).args([input]))?;
    terminal
        .wait_until(|screen| screen.row_text(2).contains(input) && screen.contains("Properties"))?;
    terminal.send(Key::Char('Y'))?;
    let screen = terminal.snapshot_after(|screen| copy_target(screen, "Code Point"))?;
    assert!(!footer_contains(&screen, &["Target"]), "{screen}");
    if surrogate {
        assert!(screen.contains("Format   Code Point List"), "{screen}");
        assert!(!footer_contains(&screen, &["Format"]), "{screen}");
    } else {
        press_and_wait(&mut terminal, Key::Right, |screen| {
            copy_preview(screen, r#""\uD83D\uDE00""#)
        })?;
    }
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        footer_contains(screen, &["Y Copy..."])
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_comparison_opens_copy_formats_for_the_whole_selected_result()
-> termlens::Result<()> {
    let mut terminal = spawn(command().size(60, 16).args(["A\u{301}ﬃ"]))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    press_and_wait(&mut terminal, Key::Char('n'), |screen| {
        normalization_form(screen, "NFC")
    })?;
    terminal.send(Key::Down)?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        normalization_form(screen, "NFKC")
    })?;
    terminal.send(Key::Char('Y'))?;
    let screen = terminal.snapshot_after(|screen| copy_target(screen, "Whole Text"))?;
    assert!(!footer_contains(&screen, &["Target"]), "{screen}");
    press_and_wait(&mut terminal, Key::Right, |screen| {
        copy_preview(screen, r#""\u00C1ffi""#)
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        footer_contains(screen, &["y Copy", "Y Copy..."])
    })?;
    quit(&mut terminal)?;
    Ok(())
}
