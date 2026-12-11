use termlens::Key;

use crate::support::{
    TestFiles, command, footer_contains, quit, resize_and_wait, selected_mapping_point,
    selected_property, spawn,
};

#[test]
fn follows_a_single_case_mapping_and_returns_to_the_source_inspector() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["é"]))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("U+00E9"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_property(screen, "General Category"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_property(screen, "Uppercase Mapping"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+00C9")
            && selected_property(screen, "Character")
            && !screen.contains("┌ Uppercase Mapping ")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+00E9") && selected_property(screen, "Uppercase Mapping")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn chooses_a_mapping_component_after_help_resizing_and_cancellation() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["é"]))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("U+00E9"))?;
    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| selected_property(screen, "Unicode Version"))?;
    terminal.send(Key::Up)?;
    terminal.wait_until(|screen| selected_property(screen, "Decomposition"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ")
            && selected_mapping_point(screen, 1, "U+0065")
            && footer_contains(screen, &["Enter Inspect", "Esc Cancel"])
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 2, "U+0301"))?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| screen.contains("Keybindings · Follow Mapping"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ")
            && selected_mapping_point(screen, 2, "U+0301")
            && !screen.contains("Keybindings")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(6).contains("┌ Decomposition ")
            && selected_mapping_point(screen, 2, "U+0301")
            && footer_contains(screen, &["Enter Inspect", "Esc Cancel"])
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+00E9")
            && selected_property(screen, "Decomposition")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ") && selected_mapping_point(screen, 1, "U+0065")
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 2, "U+0301"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+0301")
            && selected_property(screen, "Character")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.snapshot_after(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+00E9")
            && selected_property(screen, "Decomposition")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn follows_long_mappings_with_custom_dialog_bindings() -> termlens::Result<()> {
    let files = TestFiles::new(
        r#"
            [keybindings.inspector]
            activate = ['f2']

            [keybindings.mapping_dialog]
            move_down = ['n']
            activate = ['f3']
            close = ['f4']
        "#,
    )?;
    let mut terminal = spawn(files.command().args(["U+FDFA"]))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("U+FDFA"))?;
    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| selected_property(screen, "Unicode Version"))?;
    terminal.send(Key::Up)?;
    terminal.wait_until(|screen| selected_property(screen, "Decomposition"))?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ")
            && selected_mapping_point(screen, 1, "U+0635")
            && footer_contains(screen, &["F3 Inspect", "F4 Cancel"])
    })?;
    terminal.send(Key::Char('n'))?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 2, "U+0644"))?;
    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 18, "U+0645"))?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(4).contains("┌ Decomposition ")
            && selected_mapping_point(screen, 18, "U+0645")
            && footer_contains(screen, &["F3 Inspect", "F4 Cancel"])
    })?;
    terminal.send(Key::F(3))?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+0645")
            && selected_property(screen, "Character")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+FDFA") && selected_property(screen, "Decomposition")
    })?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ") && selected_mapping_point(screen, 1, "U+0635")
    })?;
    terminal.send(Key::F(4))?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+FDFA")
            && selected_property(screen, "Decomposition")
    })?;
    quit(&mut terminal)?;
    Ok(())
}
