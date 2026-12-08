// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, rems,
};

use crate::games;
use crate::hotkeys;
use crate::updates;
use crate::win;

use super::layout::{Note, card, label, muted, page_column, row};
use super::view::{SettingsView, Status};

impl SettingsView {
    pub(super) fn render_general_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let dir = self.path.parent().map(Path::to_path_buf);
        page_column()
            .child(div().text_xl().font_semibold().child("General"))
            .child(
                card("Overlay", cx)
                    .child(row(
                        label("Show crosshair", Note::None, cx),
                        Switch::new("visible")
                            .checked(self.draft.visible)
                            .accessibility_label("Show crosshair")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit(cx, |cfg| cfg.visible = on);
                            })),
                        cx,
                    ))
                    .child(row(
                        label(
                            "Hide while in Settings",
                            Note::Hint(
                                "Hides the screen overlay while this window is focused".into(),
                            ),
                            cx,
                        ),
                        Switch::new("hide-in-settings")
                            .checked(self.draft.hide_in_settings)
                            .accessibility_label("Hide while in Settings")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit(cx, |cfg| cfg.hide_in_settings = on);
                            })),
                        cx,
                    ))
                    .child(row(
                        label(
                            "Follow the game's monitor",
                            Note::Hint(
                                "Center on the monitor of the focused window instead of the primary one"
                                    .into(),
                            ),
                            cx,
                        ),
                        Switch::new("follow-monitor")
                            .checked(self.draft.follow_active_monitor)
                            .accessibility_label("Follow the game's monitor")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit(cx, |cfg| cfg.follow_active_monitor = on);
                            })),
                        cx,
                    )),
            )
            .child(self.render_startup_card(cx))
            .child(self.render_auto_show(cx))
            .child(
                card("Configuration", cx).child(row(
                    label("Config file", Note::Hint(self.path.display().to_string().into()), cx),
                    Button::new("open-config-folder")
                        .outline()
                        .small()
                        .icon(IconName::FolderOpen)
                        .label("Show in folder")
                        .disabled(dir.is_none())
                        .on_click(move |_, _, _| {
                            if let Some(dir) = &dir {
                                win::shell_open(dir);
                            }
                        }),
                    cx,
                )),
            )
            .into_any_element()
    }

    fn render_startup_card(&self, cx: &mut Context<Self>) -> Div {
        let startup_note = match &self.startup_error {
            Some(err) => Note::Error(err.clone()),
            None => Note::Hint("Launch automatically when you sign in to Windows".into()),
        };
        card("Startup", cx)
            .child(row(
                label("Start with Windows", startup_note, cx),
                Switch::new("start-with-windows")
                    .checked(self.start_with_windows)
                    .accessibility_label("Start with Windows")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.toggle_start_with_windows(*on, cx);
                    })),
                cx,
            ))
            .child(row(
                label(
                    "Start minimized",
                    Note::Hint("Start quietly in the system tray without opening Settings".into()),
                    cx,
                ),
                Switch::new("start-minimized")
                    .checked(self.draft.start_minimized)
                    .accessibility_label("Start minimized")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.edit(cx, |cfg| cfg.start_minimized = on);
                    })),
                cx,
            ))
            .child(row(
                label(
                    "Check for updates on launch",
                    Note::Hint(
                        "Checks GitHub once when the app starts. Nothing about you is sent.".into(),
                    ),
                    cx,
                ),
                Switch::new("check-for-updates")
                    .checked(self.draft.check_for_updates)
                    .accessibility_label("Check for updates on launch")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.set_check_for_updates(*on, cx);
                    })),
                cx,
            ))
    }

    fn render_auto_show(&self, cx: &mut Context<Self>) -> Div {
        let auto = &self.draft.auto_show;
        let view = cx.entity().downgrade();
        let rules = auto.rules.iter().map(|(exe, &is_game)| {
            let (toggled, removed) = (exe.clone(), exe.clone());
            row(
                label(
                    exe.clone(),
                    Note::Hint(
                        if is_game {
                            "Counts as a game"
                        } else {
                            "Never counts as a game"
                        }
                        .into(),
                    ),
                    cx,
                ),
                h_flex()
                    .gap_2()
                    .child(
                        Switch::new(SharedString::from(format!("rule-{exe}")))
                            .checked(is_game)
                            .accessibility_label(format!("{exe} counts as a game"))
                            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                                let (exe, on) = (toggled.clone(), *on);
                                this.edit(cx, |cfg| {
                                    cfg.auto_show.rules.insert(exe, on);
                                });
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("remove-rule-{exe}")))
                            .ghost()
                            .small()
                            .label("Remove")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let exe = removed.clone();
                                this.edit(cx, |cfg| {
                                    cfg.auto_show.rules.remove(&exe);
                                });
                            })),
                    ),
                cx,
            )
        });
        let add = Button::new("add-game-rule")
            .outline()
            .small()
            .icon(IconName::Plus)
            .label("Add app")
            .dropdown_menu(move |menu, _, _| {
                let apps = games::running_apps();
                if apps.is_empty() {
                    return menu.item(PopupMenuItem::new("No apps with a window").disabled(true));
                }
                apps.into_iter().fold(menu, |menu, exe| {
                    let view = view.clone();
                    menu.item(PopupMenuItem::new(exe.clone()).on_click(move |_, _, cx| {
                        let exe = exe.clone();
                        let _ = view.update(cx, |this, cx| {
                            this.edit(cx, |cfg| {
                                cfg.auto_show.rules.insert(exe, true);
                            });
                        });
                    }))
                })
            });
        card("Auto-show", cx)
            .child(row(
                label(
                    "Only while a game is focused",
                    Note::Hint(
                        "Hides the crosshair when you tab out of, minimize or quit the game".into(),
                    ),
                    cx,
                ),
                Switch::new("auto-show")
                    .checked(auto.enabled)
                    .accessibility_label("Only while a game is focused")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.edit(cx, |cfg| cfg.auto_show.enabled = on);
                    })),
                cx,
            ))
            .child(row(
                label(
                    "Recognize games automatically",
                    Note::Hint(
                        "Uses Discord's public list of game executables, downloaded about once a day. \
                         Nothing about you is sent."
                            .into(),
                    ),
                    cx,
                ),
                Switch::new("discord-catalog")
                    .checked(auto.discord_catalog)
                    .disabled(!auto.enabled)
                    .accessibility_label("Recognize games automatically")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.edit(cx, |cfg| cfg.auto_show.discord_catalog = on);
                    })),
                cx,
            ))
            .children(rules)
            .child(row(
                label(
                    "Apps",
                    Note::Hint(
                        "Add a game that isn't recognized, or an app that shouldn't count".into(),
                    ),
                    cx,
                ),
                add,
                cx,
            ))
    }

    pub(super) fn render_shortcuts_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let enabled = self.draft.hotkeys.enabled;
        let labels = [
            "Show or hide crosshair",
            "Next preset",
            "Previous preset",
            "Nudge up 1 px",
            "Nudge down 1 px",
            "Nudge left 1 px",
            "Nudge right 1 px",
            "Reset offset",
            "Open settings",
        ];
        let rows = hotkeys::bindings(&self.draft.hotkeys)
            .into_iter()
            .zip(labels)
            .zip(&self.hotkey_inputs)
            .map(|(((_, text, _), title), input)| {
                let note = match hotkeys::validate(text) {
                    Ok(()) => Note::None,
                    Err(e) => Note::Error(e.into()),
                };
                row(
                    label(title, note, cx),
                    Input::new(input).small().w(rems(11.)),
                    cx,
                )
            });
        page_column()
            .child(
                v_flex()
                    .gap_0p5()
                    .child(div().text_xl().font_semibold().child("Shortcuts"))
                    .child(muted(
                        "Global shortcuts work while a game is focused. Turn them on and enter a \
                         key combo for any action you want — examples: Alt+Shift+X, Ctrl+Alt+F9, \
                         Alt+Shift+Up.",
                        cx,
                    )),
            )
            .child(
                card("Shortcuts", cx)
                    .child(row(
                        label(
                            "Enable global shortcuts",
                            Note::Hint(
                                "Off by default so no keys are grabbed until you need them".into(),
                            ),
                            cx,
                        ),
                        Switch::new("hotkeys-enabled")
                            .checked(enabled)
                            .accessibility_label("Enable global shortcuts")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit(cx, |cfg| cfg.hotkeys.enabled = on);
                            })),
                        cx,
                    ))
                    .when(enabled, |card| card.children(rows)),
            )
            .into_any_element()
    }

    pub(super) fn render_status_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let pending = self.apply_task.is_some();
        let (text, color): (SharedString, Hsla) = match (&self.load_error, &self.status) {
            (Some(e), _) => (
                format!("config.toml couldn't be read: {e}").into(),
                theme.warning,
            ),
            _ if pending => ("Applying…".into(), theme.muted_foreground),
            (_, Status::Idle) => (
                "Changes apply to the overlay as you edit".into(),
                theme.muted_foreground,
            ),
            (_, Status::Applied) => ("Applied to the overlay".into(), theme.muted_foreground),
            (_, Status::SavedWithoutOverlay) => (
                "Saved. The overlay isn't running, so it shows these changes next time it starts."
                    .into(),
                theme.muted_foreground,
            ),
            (_, Status::Held(reason)) => (format!("Not applied: {reason}").into(), theme.warning),
            (_, Status::Failed(reason)) => (reason.clone(), theme.danger),
        };
        let dot = |color: Hsla| div().size_1p5().rounded_full().bg(color);
        let update_status: Option<AnyElement> = match self
            .update
            .as_ref()
            .filter(|_| self.draft.check_for_updates)
        {
            Some(updates::Status::UpToDate) => Some(
                h_flex()
                    .gap_1p5()
                    .text_color(theme.muted_foreground)
                    .child(dot(theme.success))
                    .child("Up to date")
                    .into_any_element(),
            ),
            Some(updates::Status::Available { version, .. }) => Some(
                Button::new("update-available")
                    .ghost()
                    .xsmall()
                    .tooltip(format!("Open v{version} on GitHub"))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(dot(theme.warning))
                            .child("New version available"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open_update_release(cx)))
                    .into_any_element(),
            ),
            None => None,
        };
        h_flex()
            .flex_none()
            .w_full()
            .px_4()
            .py_2()
            .gap_3()
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.status_bar_border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(color)
                    .truncate()
                    .child(text),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_3()
                    .text_xs()
                    .children(update_status)
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(format!("v{}", updates::VERSION)),
                    ),
            )
            .when(self.load_error.is_some(), |bar| {
                bar.child(
                    Button::new("replace-config")
                        .small()
                        .danger()
                        .label("Replace config.toml")
                        .on_click(cx.listener(|this, _, _, cx| this.replace_unreadable_config(cx))),
                )
            })
            .child(
                Button::new("revert")
                    .small()
                    .outline()
                    .label("Revert changes")
                    .disabled(self.draft.same_settings(&self.original))
                    .tooltip("Restore the settings from when this window opened")
                    .on_click(cx.listener(|this, _, window, cx| this.revert(window, cx))),
            )
            .into_any_element()
    }
}
