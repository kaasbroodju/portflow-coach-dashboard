//! Searching, filtering, the legend and choosing columns (spec 001, F3, F13-F17, F19, F23).

use domain::{Choice, Column, ColumnKind, Filters, Grouping, Overview, StudentTable, Who};
use gpui::prelude::*;
use gpui::{Context, Div, SharedString, Stateful, div, px};
use ui::theme;
use ui::{Icon, Popover, Select, fold_arrow, icon};

use super::{SettingsPlace, TableEvent, TableView, add_button, card};
use crate::charts::tick;
use crate::evaluation_parts::SIDE;
use crate::level_colours::example;
use crate::parts::shown_count;

type Choices<T> = Vec<(Option<T>, SharedString)>;

/// The first choice is "all of them".
fn choices<T>(
    all: impl Into<SharedString>,
    items: impl IntoIterator<Item = (T, String)>,
) -> Choices<T> {
    let items = items.into_iter();
    let items = items.map(|(value, label)| (Some(value), label.into()));
    [(None, all.into())].into_iter().chain(items).collect()
}

fn small_button(name: &'static str) -> Stateful<Div> {
    div()
        .id(name)
        .debug_selector(|| name.into())
        .px(px(12.))
        .py(px(7.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
        .text_size(px(14.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
}

fn beside_add_button(line: Div, cx: &mut Context<TableView>) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(10.))
        .child(line)
        .child(add_button("+ Student toevoegen", cx))
}

impl TableView {
    /// Above the table: everything, or without the filters when they are above the page.
    pub(super) fn toolbar(
        &self,
        overview: &Overview,
        has_filters: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let shortcut = if cfg!(target_os = "macos") {
            "⌘K"
        } else {
            "Ctrl+K"
        };
        let search = div()
            .flex_1()
            .min_w(px(160.))
            .relative()
            .text_size(px(14.))
            .child(self.search.clone())
            .when(self.searched.is_empty(), |search| {
                search.child(
                    div()
                        .absolute()
                        .right(px(10.))
                        .top(px(9.))
                        .text_size(px(12.))
                        .text_color(theme::text_faint())
                        .child(shortcut),
                )
            });
        // On the page with evaluations the choice "wie" is above everything, and in the list of
        // students it is one of the filters (spec 028, F7).
        let has_who = has_filters && self.table == StudentTable::Overview;
        let is_list = self.table == StudentTable::List;
        let top = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(search)
            .when(has_who, |top| top.child(self.who(overview, cx)))
            .when(has_filters, |top| top.child(self.fold(cx)));
        let is_unfolded = has_filters && !self.is_compact;
        div()
            .flex_none()
            .px(px(SIDE))
            .pt(px(20.))
            .pb(px(12.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(top)
            .when(is_unfolded, |toolbar| {
                let who = is_list.then(|| self.who(overview, cx));
                let filters = div().flex_1().min_w_0().flex().gap(px(10.));
                let filters = filters
                    .children(who)
                    .child(self.filter_line(overview, true, cx));
                if is_list {
                    toolbar.child(self.management_bar(cx)).child(filters)
                } else {
                    toolbar.child(beside_add_button(filters, cx))
                }
            })
            .when(is_unfolded || !has_filters, |toolbar| {
                toolbar.child(self.legend_line(overview, cx))
            })
    }

    /// The filters above all parts of the overview (spec 066, F4; spec 082, F6).
    pub fn filter_bar(&self, can_group: bool, cx: &mut Context<Self>) -> Option<Div> {
        let overview = self.overview.as_ref()?;
        let top = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(self.who(overview, cx))
            .child(div().flex_1())
            .child(self.fold(cx));
        let bar = card()
            .debug_selector(|| "filterbalk".into())
            .flex_none()
            .px(px(SIDE))
            .py(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(top)
            .when(!self.is_compact, |bar| {
                let filters = self.filter_line(overview, can_group, cx).flex_1();
                bar.child(beside_add_button(filters, cx))
            });
        Some(bar)
    }

    /// Below the first line, so that the button with the filters never moves (spec 028, F1).
    fn management_bar(&self, cx: &mut Context<Self>) -> Div {
        let counts = self.counts().into_iter().flatten().map(shown_count);
        let counts = div().flex_1().flex().gap(px(28.)).children(counts);
        beside_add_button(counts, cx)
    }

    fn fold(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let label = match self.changed_filters().len() {
            0 => "Filters".into(),
            count => format!("Filters · {count}"),
        };
        small_button("Filters")
            .child(icon(Icon::Sliders, px(16.)).text_color(theme::text()))
            .child(label)
            .child(fold_arrow(!self.is_compact))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_compact(cx)))
    }

    /// Which students the page is about.
    pub fn who_select(&self, cx: &mut Context<Self>) -> Option<Select> {
        Some(self.who(self.overview.as_ref()?, cx))
    }

    fn who(&self, overview: &Overview, cx: &mut Context<Self>) -> Select {
        let who = overview.who_choices(self.table).into_iter();
        let who = who.map(|(who, label)| (who, label.into())).collect();
        self.select("wie", who, self.filters.who, cx, |filters, who| {
            filters.who = who;
        })
    }

    fn select<T: Copy + PartialEq + 'static>(
        &self,
        name: impl Into<SharedString>,
        choices: Vec<(T, SharedString)>,
        chosen: T,
        cx: &mut Context<Self>,
        set: impl Fn(&mut Filters, T) + 'static,
    ) -> Select {
        let place = choices.iter().position(|(value, _)| *value == chosen);
        let (values, labels): (Vec<T>, Vec<SharedString>) = choices.into_iter().unzip();
        let page = cx.entity();
        Select::new(
            name,
            labels,
            place.unwrap_or_default(),
            move |place, _, cx| {
                page.update(cx, |page, cx| {
                    let mut filters = page.filters.clone();
                    set(&mut filters, values[place]);
                    page.filter(filters, cx);
                });
            },
        )
    }

    fn filter_line(&self, overview: &Overview, can_group: bool, cx: &mut Context<Self>) -> Div {
        let filters = &self.filters;
        let semesters = (1..=8).map(|number| (number, format!("Semester {number}")));
        let labels = |items: &[Choice]| -> Vec<(i64, String)> {
            let items = items.iter();
            items
                .map(|item| (item.id, item.label().to_string()))
                .collect()
        };
        let (tribes, tracks) = (labels(&overview.tribes), labels(&overview.tracks));
        // Only when there are tribes (spec 072, F6).
        let tribe = (!tribes.is_empty()).then(|| {
            let tribes = choices("Alle tribes", tribes);
            self.select("tribe", tribes, filters.tribe, cx, |filters, tribe| {
                filters.tribe = tribe;
            })
        });
        // Spec 024, G2.
        let own = overview.custom_columns.iter();
        let own = own.filter(|column| column.details.kind == ColumnKind::Choice);
        let own = own.map(|column| {
            let (id, name) = (column.id, &column.details.name);
            let all = format!("Alle {}", name.to_lowercase());
            let items = choices(all, labels(&column.choices));
            let chosen = filters.custom.get(&id).copied();
            self.select(
                format!("filter {name}"),
                items,
                chosen,
                cx,
                move |filters, item| {
                    match item {
                        Some(item) => filters.custom.insert(id, item),
                        None => filters.custom.remove(&id),
                    };
                },
            )
        });
        let own: Vec<Select> = own.collect();
        let squads = overview.squads.iter();
        let squads = squads.map(|squad| (squad.id, squad.long_name().to_string()));
        let guilds = overview.guilds.iter();
        let guilds = guilds.map(|guild| (guild.id, format!("{} · {}", guild.code, guild.name)));
        let groupings = overview.groupings().into_iter().map(|(grouping, label)| {
            let label = match grouping {
                Grouping::None => label.into(),
                _ => format!("Groeperen: {label}").into(),
            };
            (grouping, label)
        });
        let grouping = filters.grouping;
        let grouping = grouping.unwrap_or_else(|| overview.standard_grouping());
        let to_encourage = small_button("Aan te sporen")
            .child(tick(filters.with_signal))
            .child("Aan te sporen")
            .on_click(cx.listener(|this, _, _, cx| {
                let with_signal = !this.filters.with_signal;
                let filters = Filters {
                    with_signal,
                    ..this.filters.clone()
                };
                this.filter(filters, cx);
            }));
        let clear = div()
            .id("Filters wissen")
            .debug_selector(|| "Filters wissen".into())
            .text_size(px(14.))
            .text_color(theme::text_muted())
            .underline()
            .cursor_pointer()
            .child("Filters wissen")
            .on_click(cx.listener(|this, _, _, cx| {
                // The choice "wie" of the page with evaluations is not one of these filters.
                let who = match this.table {
                    StudentTable::Evaluations => this.filters.who,
                    StudentTable::Overview | StudentTable::List => Who::default(),
                };
                let filters = Filters {
                    who,
                    ..Filters::default()
                };
                this.filter(filters, cx);
            }));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .child(self.select(
                "semester",
                choices("Alle semesters", semesters),
                filters.semester,
                cx,
                |filters, semester| filters.semester = semester,
            ))
            .children(tribe)
            .child(self.select(
                "invulling",
                choices("Alle invullingen", tracks),
                filters.track,
                cx,
                |filters, track| filters.track = track,
            ))
            .child(self.select(
                "project",
                choices("Alle projecten", squads),
                filters.squad,
                cx,
                |filters, squad| filters.squad = squad,
            ))
            .child(self.select(
                "gilde",
                choices("Alle gildes", guilds),
                filters.guild,
                cx,
                |filters, guild| filters.guild = guild,
            ))
            .children(own)
            .when(can_group, |line| {
                line.child(self.select(
                    "groeperen",
                    groupings.collect(),
                    grouping,
                    cx,
                    |filters, grouping| filters.grouping = Some(grouping),
                ))
            })
            .child(to_encourage)
            .when(!self.changed_filters().is_empty(), |line| line.child(clear))
    }

    /// The legend; a tick turns the colour of those cells on or off (spec 001, F23).
    fn legend_line(&self, overview: &Overview, cx: &mut Context<Self>) -> Div {
        let kinds = match self.table {
            StudentTable::Overview | StudentTable::Evaluations => self.colours.scheme.kinds(),
            StudentTable::List => &[],
        };
        let items = kinds.iter().map(|&kind| {
            div()
                .id(kind.key())
                .debug_selector(|| kind.label().into())
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .child(tick(!self.colours.is_off(kind)))
                .child(example(kind, self.colours.shown(kind)))
                .child(kind.label())
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_colour(kind, cx)))
        });
        let items: Vec<_> = items.collect();
        let legend = div()
            .flex_1()
            .flex()
            .flex_wrap()
            .gap_x(px(18.))
            .gap_y(px(6.))
            .text_size(px(13.))
            .text_color(theme::text_muted())
            .children(items);
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(legend)
            .child(self.column_menu(overview, cx))
    }

    /// Spec 001, F3. It stays open, to choose more than one column.
    fn column_menu(&self, overview: &Overview, cx: &mut Context<Self>) -> Popover {
        let columns = overview.ordered_columns(self.table, &self.column_order);
        // The skills are always there (spec 068, F9).
        let columns = columns
            .into_iter()
            .filter(|column| *column != Column::Levels);
        let columns = columns.map(|column| {
            let title = overview.column_title(column);
            (column, title, self.columns.contains(&column))
        });
        let columns: Vec<_> = columns.collect();
        let (page, table) = (cx.entity(), self.table);
        let button = small_button("Kolommen")
            .debug_selector(|| "kolommen kiezen".into())
            .child("Kolommen");
        let has_order = table != StudentTable::List;
        Popover::new("kolommen", button, move |close, _, _| {
            let lines = columns.into_iter().map(|(column, title, is_on)| {
                let page = page.clone();
                let name = format!("kolom {title}");
                div()
                    .id(SharedString::from(column.key(table)))
                    .debug_selector(|| name)
                    .px(px(8.))
                    .py(px(5.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::page()))
                    .child(tick(is_on))
                    .child(title)
                    .on_click(move |_, _, cx| {
                        page.update(cx, |page, cx| page.toggle_column(column, cx));
                    })
            });
            let page = page.clone();
            let lines: Vec<_> = lines.collect();
            // Spec 068, F12.
            let order = "Volgorde aanpassen";
            let order = div()
                .id(order)
                .debug_selector(|| order.into())
                .mt(px(6.))
                .px(px(8.))
                .underline()
                .cursor_pointer()
                .text_color(theme::text_muted())
                .child(order)
                .on_click(move |_, _, cx| {
                    close.close(cx);
                    page.update(cx, |_, cx| {
                        cx.emit(TableEvent::Settings(SettingsPlace::Overview))
                    });
                });
            div()
                .p(px(10.))
                .min_w(px(220.))
                .text_size(px(14.))
                .children(lines)
                .when(has_order, |menu| menu.child(order))
        })
        .right_aligned()
    }
}
