// SPDX-License-Identifier: GPL-3.0-or-later

use gpui_kit::component::button::{Button, ButtonVariant};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::{Icon, IconName, Sizable as _, WindowExt as _};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, IntoElement, Point, Styled as _, WeakEntity, Window, rems,
};

use crate::config::{Selected, Source};
use crate::presets;

use super::view::{Page, SettingsView};

pub(super) fn source_icon(source: &Source) -> Icon {
    match source {
        Source::Design(_) => Icon::new(IconName::Palette),
        Source::CsCode { .. } => Icon::new(gpui_kit::assets::IconName::Crosshair),
        Source::Image { .. } => Icon::new(gpui_kit::assets::IconName::Image),
    }
}

impl SettingsView {
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let on_page = self.page == Page::Crosshair;
        let count = self.draft.crosshairs.len();

        let mine: Vec<SidebarMenuItem> = if self.draft.crosshairs.is_empty() {
            vec![SidebarMenuItem::new("Nothing here yet").disable(true)]
        } else {
            self.draft
                .crosshairs
                .iter()
                .enumerate()
                .map(|(ix, c)| {
                    let selected = Selected::Custom { id: c.id };
                    let (menu_view, menu_selected) = (view.clone(), selected.clone());
                    SidebarMenuItem::new(c.name.clone())
                        .icon(source_icon(&c.source))
                        .active(on_page && self.draft.active == selected)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(selected.clone(), window, cx);
                        }))
                        .context_menu(move |menu, _, _| {
                            custom_menu(menu, &menu_view, &menu_selected, ix, count)
                        })
                })
                .collect()
        };

        let presets: Vec<SidebarMenuItem> = presets::all()
            .iter()
            .map(|preset| {
                let selected = Selected::Preset {
                    id: preset.id.into(),
                };
                let (menu_view, menu_selected) = (view.clone(), selected.clone());
                SidebarMenuItem::new(preset.name)
                    .icon(source_icon(&preset.source))
                    .active(on_page && self.draft.active == selected)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(selected.clone(), window, cx);
                    }))
                    .context_menu(move |menu, _, _| preset_menu(menu, &menu_view, &menu_selected))
            })
            .collect();

        let page = |label: &'static str, icon: Icon, page: Page| {
            SidebarMenuItem::new(label)
                .icon(icon)
                .active(self.page == page)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = page;
                    this.scroll.set_offset(Point::default());
                    cx.notify();
                }))
        };
        let pages = [
            page("General", Icon::new(IconName::Settings), Page::General),
            page(
                "Shortcuts",
                Icon::new(gpui_kit::assets::IconName::Keyboard),
                Page::Shortcuts,
            ),
        ];

        let new = Button::new("new-crosshair")
            .outline()
            .small()
            .w_full()
            .icon(IconName::Plus)
            .label("New crosshair")
            .dropdown_menu(move |menu, _, _| {
                let (design, import, image) = (view.clone(), view.clone(), view.clone());
                menu.item(
                    PopupMenuItem::new("Design your own").on_click(move |_, window, cx| {
                        let _ = design.update(cx, |this, cx| this.add_design(window, cx));
                    }),
                )
                .item(
                    PopupMenuItem::new("Import a code…").on_click(move |_, window, cx| {
                        let _ = import.update(cx, |this, cx| this.open_import(window, cx));
                    }),
                )
                .item(
                    PopupMenuItem::new("Image file…").on_click(move |_, window, cx| {
                        let _ = image.update(cx, |_, cx| Self::add_image(window, cx));
                    }),
                )
            });

        Sidebar::new("sidebar")
            .w(rems(13.5))
            .collapsible(false)
            .header(new)
            .child(SidebarGroup::new("My crosshairs").child(SidebarMenu::new().children(mine)))
            .child(SidebarGroup::new("Presets").child(SidebarMenu::new().children(presets)))
            .child(SidebarGroup::new("Settings").child(SidebarMenu::new().children(pages)))
            .into_any_element()
    }

    pub(super) fn confirm_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.current().map_or_default(|c| c.name);
        let view = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            alert
                .title(format!("Delete “{name}”?"))
                .description("Its share code keeps working; import it again to get it back.")
                .confirm()
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    let _ = view.update(cx, |this, cx| this.delete_custom(window, cx));
                    true
                })
        });
    }
}

fn command(
    view: &WeakEntity<SettingsView>,
    selected: &Selected,
    run: fn(&mut SettingsView, &mut Window, &mut Context<SettingsView>),
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (view, selected) = (view.clone(), selected.clone());
    move |_, window, cx| {
        let _ = view.update(cx, |this, cx| {
            this.select(selected.clone(), window, cx);
            run(this, window, cx);
        });
    }
}

pub(super) fn custom_menu(
    menu: PopupMenu,
    view: &WeakEntity<SettingsView>,
    selected: &Selected,
    ix: usize,
    count: usize,
) -> PopupMenu {
    menu.item(PopupMenuItem::new("Duplicate").on_click(command(
        view,
        selected,
        SettingsView::duplicate,
    )))
    .item(
        PopupMenuItem::new("Move up")
            .disabled(ix == 0)
            .on_click(command(view, selected, |this, window, cx| {
                this.move_custom(true, window, cx);
            })),
    )
    .item(
        PopupMenuItem::new("Move down")
            .disabled(ix + 1 >= count)
            .on_click(command(view, selected, |this, window, cx| {
                this.move_custom(false, window, cx);
            })),
    )
    .separator()
    .item(PopupMenuItem::new("Delete…").danger().on_click(command(
        view,
        selected,
        SettingsView::confirm_delete,
    )))
}

fn preset_menu(menu: PopupMenu, view: &WeakEntity<SettingsView>, selected: &Selected) -> PopupMenu {
    menu.item(PopupMenuItem::new("Customize").on_click(command(
        view,
        selected,
        SettingsView::duplicate,
    )))
}
