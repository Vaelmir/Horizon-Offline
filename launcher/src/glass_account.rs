//! Settings' Account card in the glass look, as the mockup's: who plays now (a big head, the
//! name, how), and the Microsoft card beside it with its white Sign in with Microsoft button.
//!
//! Not in the mockup, kept in its patterns: the Microsoft accounts already signed in (in the
//! Microsoft card, with Play as, Refresh and Sign out), the sign-in's code, progress and problems.

use super::*;
use crate::glass_ui::{self as ui, white, Tone};
use crate::line_edit;
use gpui::MouseButton;
use horizon_theme::glass::{ink, radius};

impl Launcher {
    pub(super) fn glass_account(&mut self, cx: &mut Context<Self>) -> Div {
        let left = self.glass_who_plays();
        let card = self.glass_offline_card(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(left.w_full().min_w_0().p(px(20.)))
            .child(card.p(px(20.)))
    }

    /// The player now.
    fn glass_who_plays(&self) -> Div {
        let t = self.theme;
        let (uuid, name, status) = if let Some(offline) = &self.accounts.offline_selected {
            (
                None,
                offline.clone(),
                (Tone::Off, tr("Offline · single player and LAN worlds")),
            )
        } else {
            match self.accounts.selected() {
                Some(a) => (
                    Some(a.uuid.clone()),
                    a.name.clone(),
                    (Tone::Live, tr("Microsoft account · online servers too")),
                ),
                None => (
                    None,
                    self.settings.offline_name.clone(),
                    (Tone::Off, tr("Offline · single player and LAN worlds")),
                ),
            }
        };
        let head = div()
            .flex_none()
            .size(px(80.))
            .rounded(px(20.))
            .overflow_hidden()
            .child(
                self.profile_heads
                    .draw(uuid.as_deref(), 80., self.scale, &t),
            );
        let header = div().flex().items_center().gap(px(20.)).child(head).child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(10.))
                .child(
                    div()
                        .font_family(horizon_theme::glass::DISPLAY_FONT)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(32.))
                        .line_height(px(32.))
                        .text_color(white(ink::FULL))
                        .truncate()
                        .child(name),
                )
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .child(ui::dot(status.0).mt(px(7.)))
                        .child(
                            ui::text(14., FontWeight::NORMAL, 0.65)
                                .flex_1()
                                .min_w_0()
                                .line_height(px(21.))
                                .child(status.1),
                        ),
                ),
        );

        div().flex().flex_col().child(header)
    }

    /// The offline names, and the field that adds one; Play uses the picked name.
    fn glass_offline_card(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let mut chips = div().flex().flex_wrap().gap(px(8.));
        for name in self.accounts.offline.clone() {
            let plays = self.accounts.offline_selected.as_deref() == Some(name.as_str());
            let who = name.clone();
            let forget = name.clone();
            chips =
                chips.child(
                    div()
                        .id(SharedString::from(format!("offline-{name}")))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .h(px(36.))
                        .px(px(12.))
                        .rounded(px(18.))
                        .bg(if plays { white(0.16) } else { white(0.06) })
                        .when(!plays, |d| {
                            d.cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let _ = this.accounts.play_as_offline(&who);
                                    this.settings.offline_name = who.clone();
                                    this.save_settings();
                                    cx.notify();
                                }))
                        })
                        .child(ui::text(13., FontWeight::MEDIUM, 0.9).child(name.clone()))
                        .child(ui::quiet("offline-forget", tr("×"), 22., &t).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.accounts.remove_offline(&forget);
                                cx.notify();
                            }),
                        )),
                );
        }
        let focus = self.offline_focus.clone();
        let input = line_edit::content(
            &self.offline_input,
            &t,
            self.offline_focused,
            false,
            false,
            tr("Add a name"),
        );
        let field =
            div()
                .id("offline-name")
                .track_focus(&focus)
                .flex()
                .items_center()
                .h(px(44.))
                .px(px(12.))
                .rounded(px(12.))
                .bg(white(0.05))
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    match line_edit::handle(&mut this.offline_input, ev, cx) {
                        line_edit::Key::Enter => {
                            this.offline_name_add();
                            cx.notify();
                        }
                        line_edit::Key::Escape => window.blur(cx),
                        _ => {}
                    }
                }))
                .child(div().flex_1().min_w_0().child(input));
        let field = line_edit::mouse(field, cx, |this| &mut this.offline_input).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                window.focus(&this.offline_focus, cx);
                cx.notify();
            }),
        );
        let add = ui::quiet("offline-add", tr("Add"), 32., &t)
            .px(px(12.))
            .text_size(px(13.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.offline_name_add();
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(ui::text(22., FontWeight::SEMIBOLD, 0.95).child(tr("Offline accounts")))
            .child(
                ui::text(14., FontWeight::NORMAL, 0.6)
                    .child(tr("Play without a Microsoft account.")),
            )
            .child(chips)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(field.w(px(200.)))
                    .child(add),
            )
    }

    fn offline_name_add(&mut self) {
        let name = self.offline_input.text().trim().to_string();
        match self.accounts.play_as_offline(&name) {
            Ok(()) => {
                self.settings.offline_name = name;
                self.save_settings();
                self.offline_input = line_edit::LineEdit::new(String::new(), 16, 44);
            }
            Err(e) => self.client_error = Some(e),
        }
    }
}
