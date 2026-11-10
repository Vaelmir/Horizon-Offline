//! mod_menu mod - typable skin search bar replacement.
//! Compiled directly into horizon-client as a workspace crate.
//! This is a simplified stub - the full mod_menu UI is complex.
//! The skin input typability is handled directly in horizon-client/src/wardrobe_page.rs.

use horizon_client::game::Game;

pub const ID: &str = "mod_menu";
pub const NAME: &str = "Mod Menu";
pub const VERSION: &str = "0.3.5";
pub const DESCRIPTION: &str = "Lists every mod installed, with its name and description.";

pub fn mod_menu_title_buttons(title: &horizon_client_lib::title::Title, w: f32, h: f32) -> core::ops::ControlFlow<Vec<horizon_client_lib::title::Button>> {
    use core::ops::ControlFlow;
    use crate::title::native_mod_menu_title as m;
    if m::BUTTONS.enter() {
        return ControlFlow::Continue(());
    }
    let mut buttons = title.buttons(w, h);
    m::BUTTONS.leave();
    if matches!(title.mode, horizon_client_lib::title::Mode::Main) {
        for b in buttons.iter_mut() {
            if matches!(b.id, 5..=7) { b.x -= m::ROW_SHIFT; }
        }
        if let Some((x, y)) = buttons.iter().find(|b| b.id == 7).map(|b| (b.x, b.y)) {
            buttons.push(horizon_client_lib::title::Button {
                x: x + 24.0, y, w: 20.0, label: String::new(), enabled: true,
                id: m::BUTTON_ID, icon: None, trailing: None, action: None,
            });
        }
    }
    ControlFlow::Break(buttons)
}

pub mod title {
    use std::sync::atomic::{AtomicBool, Ordering};

    pub static OPEN: AtomicBool = AtomicBool::new(false);
    pub static FRESH: AtomicBool = AtomicBool::new(false);

    pub fn open() {
        OPEN.store(true, Ordering::SeqCst);
        FRESH.store(true, Ordering::SeqCst);
    }

    pub fn close() { OPEN.store(false, Ordering::SeqCst); }

    pub fn is_open() -> bool { OPEN.load(Ordering::SeqCst) }

    pub fn take_fresh() -> bool { FRESH.swap(false, Ordering::SeqCst) }

    pub struct Guard(AtomicBool);
    impl Guard {
        pub const fn new() -> Self { Self(AtomicBool::new(false)) }
        pub fn enter(&self) -> bool { self.0.swap(true, Ordering::SeqCst) }
        pub fn leave(&self) { self.0.store(false, Ordering::SeqCst); }
    }

    pub static BUTTONS: Guard = Guard::new();
    pub static DRAW: Guard = Guard::new();
    pub const BUTTON_ID: u8 = 200;
    pub const ROW_SHIFT: f32 = 12.0;
    pub const BARS: [(f32, f32, f32, f32); 3] = [(4.0, 5.0, 12.0, 2.0), (4.0, 9.0, 12.0, 2.0), (4.0, 13.0, 12.0, 2.0)];
    pub const CUBE: [&str; 14] = [
        "......11......", "....111111....", "..1111111111..", "11111111111111",
        "22111111111133", "22221111113333", "22222211333333", "22222223333333",
        "22222223333333", "22222223333333", "22222223333333", "..2222233333..",
        "....222333....", "......23......",
    ];
    pub fn cube_runs() -> Vec<(u8, u8, u8, u8)> {
        let mut runs = Vec::new();
        for (row, line) in CUBE.iter().enumerate() {
            let bytes = line.as_bytes();
            let mut col = 0;
            while col < bytes.len() {
                let shade = bytes[col];
                let mut end = col;
                while end < bytes.len() && bytes[end] == shade { end += 1; }
                if shade != b'.' { runs.push((col as u8, row as u8, (end - col) as u8, shade - b'0')); }
                col = end;
            }
        }
        runs
    }
}