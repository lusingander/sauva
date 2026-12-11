use termlens::{Key, Screen};

use crate::support::{
    TestFiles, command, footer_contains, help_for, inspector_subject, press_and_wait, quit,
    resize_and_wait, selected_mapping_point, selected_property, spawn,
};

fn mapping_selected(screen: &Screen, position: usize, code_point: &str) -> bool {
    screen.contains("┌ Decomposition ") && selected_mapping_point(screen, position, code_point)
}

fn inspector_property(screen: &Screen, code_point: &str, property: &str) -> bool {
    inspector_subject(screen, code_point) && selected_property(screen, property)
}

#[test]
fn follows_a_single_case_mapping_and_returns_to_the_source_inspector() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["é"]))?;
    terminal.wait_until(|screen| inspector_subject(screen, "U+00E9"))?;
    press_and_wait(&mut terminal, Key::Char(']'), |screen| {
        selected_property(screen, "General Category")
    })?;
    press_and_wait(&mut terminal, Key::Char(']'), |screen| {
        selected_property(screen, "Uppercase Mapping")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        inspector_property(screen, "U+00C9", "Character")
            && !screen.contains("┌ Uppercase Mapping ")
    })?;
    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        inspector_property(screen, "U+00E9", "Uppercase Mapping")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn chooses_a_mapping_component_after_help_resizing_and_cancellation() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["é"]))?;
    terminal.wait_until(|screen| inspector_subject(screen, "U+00E9"))?;
    press_and_wait(&mut terminal, Key::Char('G'), |screen| {
        selected_property(screen, "Unicode Version")
    })?;
    press_and_wait(&mut terminal, Key::Up, |screen| {
        selected_property(screen, "Decomposition")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        mapping_selected(screen, 1, "U+0065")
            && footer_contains(screen, &["Enter Inspect", "Esc Cancel"])
    })?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        selected_mapping_point(screen, 2, "U+0301")
    })?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Follow Mapping")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        mapping_selected(screen, 2, "U+0301") && !screen.contains("Keybindings")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(6).contains("┌ Decomposition ")
            && selected_mapping_point(screen, 2, "U+0301")
            && footer_contains(screen, &["Enter Inspect", "Esc Cancel"])
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        !screen.contains("┌ Decomposition ")
            && inspector_property(screen, "U+00E9", "Decomposition")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        mapping_selected(screen, 1, "U+0065")
    })?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        selected_mapping_point(screen, 2, "U+0301")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        !screen.contains("┌ Decomposition ") && inspector_property(screen, "U+0301", "Character")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.snapshot_after(|screen| {
        !screen.contains("┌ Decomposition ")
            && inspector_property(screen, "U+00E9", "Decomposition")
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
    terminal.wait_until(|screen| inspector_subject(screen, "U+FDFA"))?;
    press_and_wait(&mut terminal, Key::Char('G'), |screen| {
        selected_property(screen, "Unicode Version")
    })?;
    press_and_wait(&mut terminal, Key::Up, |screen| {
        selected_property(screen, "Decomposition")
    })?;
    press_and_wait(&mut terminal, Key::F(2), |screen| {
        mapping_selected(screen, 1, "U+0635")
            && footer_contains(screen, &["F3 Inspect", "F4 Cancel"])
    })?;
    press_and_wait(&mut terminal, Key::Char('n'), |screen| {
        selected_mapping_point(screen, 2, "U+0644")
    })?;
    press_and_wait(&mut terminal, Key::Char('G'), |screen| {
        selected_mapping_point(screen, 18, "U+0645")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(4).contains("┌ Decomposition ")
            && selected_mapping_point(screen, 18, "U+0645")
            && footer_contains(screen, &["F3 Inspect", "F4 Cancel"])
    })?;
    press_and_wait(&mut terminal, Key::F(3), |screen| {
        !screen.contains("┌ Decomposition ") && inspector_property(screen, "U+0645", "Character")
    })?;
    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        inspector_property(screen, "U+FDFA", "Decomposition")
    })?;
    press_and_wait(&mut terminal, Key::F(2), |screen| {
        mapping_selected(screen, 1, "U+0635")
    })?;
    press_and_wait(&mut terminal, Key::F(4), |screen| {
        !screen.contains("┌ Decomposition ")
            && inspector_property(screen, "U+FDFA", "Decomposition")
    })?;
    quit(&mut terminal)?;
    Ok(())
}
