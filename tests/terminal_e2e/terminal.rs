use rstest::rstest;
use termlens::{Key, Terminal};

use crate::support::{command, footer_contains, inspector_subject, quit, resize_and_wait, spawn};

#[test]
fn starts_and_restores_the_terminal_on_quit() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    let screen = terminal.snapshot_after(|screen| {
        inspector_subject(screen, "U+0041") && screen.contains("LATIN CAPITAL LETTER A")
    })?;

    assert!(screen.alternate_screen(), "{screen}");
    assert!(screen.contains("Graphics disabled"), "{screen}");

    quit(&mut terminal)?;
    assert!(!terminal.screen().alternate_screen());
    assert!(terminal.screen().cursor_visible());
    Ok(())
}

#[test]
fn starts_at_the_code_point_from_the_command_line() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["U+2192"]))?;
    let screen = terminal.snapshot_after(|screen| {
        inspector_subject(screen, "U+2192") && screen.contains("RIGHTWARDS ARROW")
    })?;

    assert!(screen.contains("Identity"), "{screen}");

    quit(&mut terminal)?;
    Ok(())
}

#[rstest]
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[case(
    r#"printf 'U+2192' | "$SAUVA_BIN" - --graphics off"#,
    &["Identity", "U+2192", "RIGHTWARDS ARROW"]
)]
#[case(
    r#"printf '41' | "$SAUVA_BIN" --text - --graphics off"#,
    &["2 code points", "U+0034", "U+0031"]
)]
#[case(
    r#"printf 'A\nB\n' | "$SAUVA_BIN" - --graphics off"#,
    &["4 code points", "U+0041", "U+000A", "U+0042"]
)]
fn starts_from_piped_stdin_and_still_accepts_keys(
    #[case] command: &str,
    #[case] expected: &[&str],
) -> termlens::Result<()> {
    let mut terminal = Terminal::builder()
        .size(100, 30)
        .env_clear()
        .env("SAUVA_BIN", env!("CARGO_BIN_EXE_sauva"))
        .args(["-c", command])
        .spawn("/bin/sh")?;
    terminal.snapshot_after(|screen| expected.iter().all(|text| screen.contains(text)))?;

    quit(&mut terminal)?;
    assert!(!terminal.screen().alternate_screen());
    assert!(terminal.screen().cursor_visible());
    Ok(())
}

#[test]
fn redraws_across_the_minimum_terminal_size_boundary() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| {
        inspector_subject(screen, "U+0041") && screen.contains("LATIN CAPITAL LETTER A")
    })?;

    resize_and_wait(&mut terminal, 59, 15, |screen| {
        screen.contains("Terminal too small")
    })?;

    resize_and_wait(&mut terminal, 60, 16, |screen| {
        inspector_subject(screen, "U+0041") && screen.contains("LATIN CAPITAL LETTER A")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
#[cfg_attr(
    windows,
    ignore = "ConPTY does not preserve Kitty graphics transmissions"
)]
fn synchronizes_kitty_glyph_updates_across_copy_dialog_transitions() -> termlens::Result<()> {
    let mut terminal = command()
        .args(["--graphics", "force"])
        .spawn(env!("CARGO_BIN_EXE_sauva"))?;
    let screen = terminal.snapshot_after(|screen| {
        inspector_subject(screen, "U+0041")
            && screen.contains("Font")
            && screen.contains("Regular")
            && screen.graphics().kitty() == 1
    })?;

    assert_eq!(screen.graphics().kitty(), 1, "{screen}");
    assert!(screen.repaints() > 0, "{screen}");

    terminal.send(Key::Char('Y'))?;
    let dialog = terminal.snapshot_after(|screen| {
        screen.contains("┌ Copy ") && footer_contains(screen, &["Enter Copy"])
    })?;
    assert_eq!(dialog.repaints(), screen.repaints() + 1);
    assert_eq!(dialog.graphics().deletes(), 1);

    terminal.send(Key::Esc)?;
    let restored = terminal.snapshot_after(|screen| {
        inspector_subject(screen, "U+0041")
            && screen.contains("Font")
            && footer_contains(screen, &["Y Copy..."])
            && screen.graphics().kitty() == 2
    })?;
    assert_eq!(restored.repaints(), dialog.repaints() + 1);

    quit(&mut terminal)?;
    assert_eq!(terminal.screen().graphics().deletes(), 2);
    Ok(())
}
