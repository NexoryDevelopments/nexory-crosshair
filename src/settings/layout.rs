// SPDX-License-Identifier: GPL-3.0-or-later

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, Div, Entity, IntoElement, ParentElement as _, SharedString, Styled as _,
    Window, div, rems,
};

pub fn page_column() -> Div {
    v_flex().w_full().max_w(rems(52.)).mx_auto().px_6().gap_4()
}

pub fn card(header: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .min_w_0()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .overflow_hidden()
        .child(
            h_flex()
                .min_h_10()
                .px_4()
                .py_2()
                .gap_2()
                .bg(theme.muted)
                .text_sm()
                .font_semibold()
                .text_color(theme.foreground)
                .child(header),
        )
}

pub fn collapsible_card(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    summary: Option<SharedString>,
    open: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    body: impl FnOnce(Div) -> Div,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let chevron = if open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let trigger = Button::new(id.into())
        .ghost()
        .w_full()
        .min_h_9()
        .px_3()
        .py_1p5()
        .aria_expanded(open)
        .on_click(on_toggle)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .text_sm()
                        .font_semibold()
                        .text_color(theme.foreground)
                        .child(
                            Icon::new(chevron)
                                .size_3p5()
                                .text_color(theme.muted_foreground),
                        )
                        .child(title.into()),
                )
                .when_some(summary, |row, text| {
                    row.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(text),
                    )
                }),
        );

    v_flex()
        .w_full()
        .min_w_0()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .overflow_hidden()
        .child(div().w_full().bg(theme.muted).child(trigger))
        .when(open, body)
}

pub fn row(label: impl IntoElement, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .w_full()
        .min_w_0()
        .min_h_11()
        .px_3p5()
        .py_2()
        .gap_x_4()
        .gap_y_2()
        .flex_wrap()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(div().flex_1().min_w_32().child(label))
        .child(h_flex().flex_none().justify_end().gap_2().child(control))
}

pub fn stacked_row(label: impl IntoElement, control: impl IntoElement, cx: &App) -> Div {
    v_flex()
        .w_full()
        .min_w_0()
        .px_3p5()
        .py_2()
        .gap_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(label)
        .child(div().w_full().min_w_0().child(control))
}

pub fn compact_slider(
    title: impl Into<SharedString>,
    state: &Entity<SliderState>,
    a11y_label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    v_flex()
        .flex_1()
        .min_w_32()
        .gap_1p5()
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .gap_2()
                .text_xs()
                .child(div().text_color(theme.foreground).child(title.into()))
                .child(div().text_color(theme.muted_foreground).child(value.into())),
        )
        .child(Slider::new(state).accessibility_label(a11y_label).w_full())
}

pub enum Note {
    None,
    Hint(SharedString),
    Error(SharedString),
}

pub fn label(text: impl Into<SharedString>, note: Note, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap_0p5()
        .text_sm()
        .child(text.into())
        .map(|label| match note {
            Note::None => label,
            Note::Hint(hint) => label.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(hint),
            ),
            Note::Error(error) => {
                label.child(div().text_xs().text_color(theme.danger).child(error))
            }
        })
}

pub fn slider_row(
    title: impl Into<SharedString>,
    note: Note,
    state: &Entity<SliderState>,
    a11y_label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    cx: &App,
) -> Div {
    row(
        label(title, note, cx),
        h_flex()
            .gap_3()
            .child(Slider::new(state).accessibility_label(a11y_label).w_40())
            .child(
                div()
                    .w_12()
                    .text_sm()
                    .text_right()
                    .text_color(cx.theme().muted_foreground)
                    .child(value.into()),
            ),
        cx,
    )
}

pub fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}
