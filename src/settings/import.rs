// SPDX-License-Identifier: GPL-3.0-or-later

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::{Context, ParentElement as _, SharedString, Styled as _, Window, div, rems};

use crate::config::{Placement, Selected, Source};
use crate::cs_code;
use crate::share_code;

use super::layout::muted;
use super::view::{SettingsView, set_text};

impl SettingsView {
    pub(super) fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let clipboard = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .filter(|text| parse_code(text).is_ok())
            .unwrap_or_default();
        set_text(&self.import_input, clipboard, window, cx);
        self.import_error = None;
        let view = cx.entity().downgrade();
        let input = self.import_input.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let error = view
                .upgrade()
                .and_then(|view| view.read(cx).import_error.clone());
            let ok_view = view.clone();
            dialog
                .title("Import a crosshair code")
                .w(rems(30.).to_pixels(window.rem_size()))
                .child(
                    v_flex()
                        .gap_2()
                        .child(Input::new(&input))
                        .child(match error {
                            Some(error) => div()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(error),
                            None => muted(
                                "Paste a NEXORY- code, or a CS2 (CS…) or CS:GO (CSGO-…) share code.",
                                cx,
                            ),
                        }),
                )
                .footer(
                    DialogFooter::new()
                        .gap_2()
                        .child(
                            DialogClose::new()
                                .child(Button::new("import-cancel").label("Cancel")),
                        )
                        .child(
                            DialogAction::new()
                                .child(Button::new("import-ok").primary().label("Import")),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    ok_view
                        .update(cx, |this, cx| this.import(window, cx))
                        .unwrap_or(true)
                })
        });
    }

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let text = self.import_input.read(cx).value().to_string();
        match parse_code(&text) {
            Ok((name, source)) => {
                self.import_error = None;
                let existing = self
                    .draft
                    .crosshairs
                    .iter()
                    .find(|c| c.source == source)
                    .map(|c| Selected::Custom { id: c.id });
                match existing {
                    Some(selected) => {
                        self.select(selected, window, cx);
                        window.push_notification("Already in My crosshairs", cx);
                    }
                    None => self.add(name.into(), Placement::default(), source, window, cx),
                }
                true
            }
            Err(error) => {
                self.import_error = Some(error);
                cx.notify();
                window.refresh();
                false
            }
        }
    }
}

fn parse_code(text: &str) -> Result<(&'static str, Source), SharedString> {
    let text = text.trim().trim_matches(|c| c == '"' || c == '\'');
    if share_code::is_share_code(text) {
        return share_code::decode(text)
            .map(|design| ("Shared crosshair", Source::Design(design)))
            .map_err(|e| SharedString::from(format!("Couldn't import: {e}.")));
    }
    match cs_code::decode(text) {
        Ok(_) => Ok((
            "CS crosshair",
            Source::CsCode {
                code: text.to_owned(),
                render_height: 0,
            },
        )),
        Err(cs_code::DecodeError::Malformed) => {
            Err("That isn't a NEXORY- or CS crosshair code.".into())
        }
        Err(e) => Err(format!("Couldn't import: {e}.").into()),
    }
}
