// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::sidebar::{Sidebar, SidebarItem, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::{
    ActiveTheme as _, Collapsible as CollapsibleTrait, Icon, IconName, Sizable as _,
    WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, Point, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, div, rems,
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

type ToggleHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone)]
struct CollapsibleGroup {
    id: SharedString,
    label: SharedString,
    count: Option<usize>,
    open: bool,
    collapsed: bool,
    on_toggle: Option<ToggleHandler>,
    menu: SidebarMenu,
}

impl CollapsibleGroup {
    fn static_group(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        menu: SidebarMenu,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count: None,
            open: true,
            collapsed: false,
            on_toggle: None,
            menu,
        }
    }

    fn collapsible(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        count: usize,
        open: bool,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        menu: SidebarMenu,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count: Some(count),
            open,
            collapsed: false,
            on_toggle: Some(Rc::new(on_toggle)),
            menu,
        }
    }
}

impl CollapsibleTrait for CollapsibleGroup {
    fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

impl SidebarItem for CollapsibleGroup {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let id = id.into();
        let theme = cx.theme();
        let header: AnyElement = match self.on_toggle {
            Some(on_toggle) => {
                let chevron = if self.open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                };
                Button::new(SharedString::from(format!("sidebar-toggle-{}", self.id)))
                    .ghost()
                    .xsmall()
                    .w_full()
                    .h_7()
                    .px_2()
                    .aria_expanded(self.open)
                    .on_click(move |event, window, cx| on_toggle(event, window, cx))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_xs()
                            .text_color(theme.sidebar_foreground.opacity(0.75))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .min_w_0()
                                    .child(Icon::new(chevron).size_3p5())
                                    .child(self.label.clone()),
                            )
                            .when_some(self.count, |row, count| {
                                row.child(
                                    div()
                                        .px_1p5()
                                        .rounded_full()
                                        .bg(theme.muted)
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(count.to_string()),
                                )
                            }),
                    )
                    .into_any_element()
            }
            None => h_flex()
                .flex_shrink_0()
                .px_2()
                .h_7()
                .items_center()
                .text_xs()
                .text_color(theme.sidebar_foreground.opacity(0.7))
                .child(self.label.clone())
                .into_any_element(),
        };

        v_flex()
            .id(id.clone())
            .role(Role::Group)
            .aria_label(self.label)
            .gap_1()
            .when(!self.collapsed, |group| group.child(header))
            .when(self.open, |group| {
                group.child(self.menu.collapsed(self.collapsed).render(
                    format!("{id}-menu"),
                    window,
                    cx,
                ))
            })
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

        let all_presets = presets::all();
        let presets_items: Vec<SidebarMenuItem> = all_presets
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

        let mine_group = CollapsibleGroup::collapsible(
            "my-crosshairs",
            "My crosshairs",
            count,
            self.draft.ui.sidebar_my_crosshairs_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| {
                    ui.sidebar_my_crosshairs_open = !ui.sidebar_my_crosshairs_open;
                });
            }),
            SidebarMenu::new().children(mine),
        );

        let presets_group = CollapsibleGroup::collapsible(
            "presets",
            "Presets",
            all_presets.len(),
            self.draft.ui.sidebar_presets_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| {
                    ui.sidebar_presets_open = !ui.sidebar_presets_open;
                });
            }),
            SidebarMenu::new().children(presets_items),
        );

        let settings_group = CollapsibleGroup::static_group(
            "settings",
            "Settings",
            SidebarMenu::new().children(pages),
        );

        Sidebar::new("sidebar")
            .w(rems(13.5))
            .collapsible(false)
            .header(new)
            .child(mine_group)
            .child(presets_group)
            .child(settings_group)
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
