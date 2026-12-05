// SPDX-License-Identifier: GPL-3.0-or-later

use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div, rems,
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

pub fn row(label: impl IntoElement, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .w_full()
        .min_w_0()
        .min_h_12()
        .px_4()
        .py_2p5()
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
        .px_4()
        .py_2p5()
        .gap_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(label)
        .child(div().w_full().min_w_0().child(control))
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
