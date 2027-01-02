//! The menu behind the avatar (spec 060), with hiding the names (spec 033).

use domain::ShownNames;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, FontWeight, ObjectFit, Stateful, div, img, px};
use ui::{Icon, Popover, icon, theme};

use crate::shell::{Page, Shell};

fn line(name: &'static str, picture: Icon) -> Stateful<Div> {
    div()
        .id(name)
        .debug_selector(|| name.into())
        .px(px(14.))
        .py(px(9.))
        .flex()
        .items_center()
        .gap(px(12.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
        .child(icon(picture, px(18.)).text_color(theme::text_muted()))
        .child(div().flex_1().child(name))
}

fn switch(is_on: bool) -> Div {
    let colour = if is_on {
        theme::primary()
    } else {
        theme::border()
    };
    div()
        .w(px(34.))
        .h(px(20.))
        .p(px(2.))
        .flex()
        .when(is_on, |switch| switch.justify_end())
        .rounded_full()
        .bg(colour)
        .child(div().size(px(16.)).rounded_full().bg(theme::card()))
}

/// Without a photo: the initials, or an icon while the name is not known.
fn plain_avatar(initials: &str) -> AnyElement {
    if initials.is_empty() {
        let colour = theme::sidebar_text_strong();
        icon(Icon::User, px(20.))
            .text_color(colour)
            .into_any_element()
    } else {
        div().child(initials.to_string()).into_any_element()
    }
}

impl Shell {
    pub(crate) fn user_menu(&self, cx: &Context<Self>) -> Popover {
        let initials = self.status.user_initials.clone();
        let picture = match &self.picture {
            Some(picture) => img(picture.clone())
                .debug_selector(|| "foto".into())
                .size(px(40.))
                .rounded_full()
                .object_fit(ObjectFit::Cover)
                .with_fallback(move || plain_avatar(&initials))
                .into_any_element(),
            None => plain_avatar(&initials),
        };
        let avatar = div()
            .id("user")
            .debug_selector(|| "gebruikersmenu".into())
            .size(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .overflow_hidden()
            .bg(theme::sidebar())
            .text_color(theme::sidebar_text_strong())
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(picture);
        let name = self.status.user_name.clone();
        let name = name.unwrap_or_else(|| "Gebruiker".into());
        let has_settings = self.menu.settings.is_in_user_menu();
        let page = self.page;
        let are_hidden = self.store.are_hidden();
        let shell = cx.entity();
        Popover::new("user", avatar, move |close, _, _| {
            let act = {
                let close = close.clone();
                move |action: fn(&mut Self, &mut Context<Self>)| {
                    let (shell, close) = (shell.clone(), close.clone());
                    move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
                        close.close(cx);
                        shell.update(cx, action);
                    }
                }
            };
            let item = |to: Page, picture| {
                line(to.title(), picture).when(page == to, |line| {
                    line.bg(theme::page()).font_weight(FontWeight::SEMIBOLD)
                })
            };
            let statistics = item(Page::MyAssessments, Icon::Sankey)
                .on_click(act(|this, cx| this.open(Page::MyAssessments, cx)));
            let settings = item(Page::Settings, Icon::Sliders)
                .on_click(act(|this, cx| this.open(Page::Settings, cx)));
            let hide = line("Namen verbergen", Icon::EyeOff)
                .child(switch(are_hidden))
                .on_click(act(|this, cx| {
                    this.hide_names(!this.store.are_hidden(), cx)
                }));
            let version = format!("Versie {}", env!("CARGO_PKG_VERSION"));
            div()
                .w(px(250.))
                .py(px(8.))
                .text_size(px(15.))
                .child(
                    div()
                        .px(px(14.))
                        .py(px(8.))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .child(statistics)
                .children(has_settings.then_some(settings))
                .child(hide)
                .child(line("Dashboard afsluiten", Icon::Power).on_click(|_, _, cx| cx.quit()))
                .child(
                    div()
                        .px(px(14.))
                        .pt(px(8.))
                        .text_size(px(12.))
                        .text_color(theme::text_muted())
                        .child(version),
                )
        })
        .right_aligned()
    }

    /// Above every page while the names are hidden (spec 033, F5).
    pub(crate) fn hidden_names_bar(&self, cx: &Context<Self>) -> Option<Div> {
        let bar = div()
            .flex_none()
            .px(px(32.))
            .py(px(6.))
            .flex()
            .gap(px(12.))
            .text_size(px(14.))
            .bg(theme::sidebar_active())
            .text_color(theme::sidebar_text_strong());
        if let Some(problem) = &self.hiding_problem {
            return Some(bar.child(problem.clone()));
        }
        self.store.are_hidden().then(|| {
            let show = div()
                .id("show-names")
                .debug_selector(|| "Namen tonen".into())
                .underline()
                .cursor_pointer()
                .child("Namen tonen")
                .on_click(cx.listener(|this, _, _, cx| this.hide_names(false, cx)));
            bar.debug_selector(|| "Namen zijn verborgen".into())
                .child("Namen zijn verborgen")
                .child(show)
        })
    }
}
