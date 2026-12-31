//! Searching, filtering, the legend and choosing columns (spec 001, F3, F13-F17, F19, F23).

use domain::{Choice, ColumnKind, Filters, Grouping, Overview, StudentTable};
use gpui::prelude::*;
use gpui::{Context, Div, SharedString, Stateful, div, px};
use ui::theme::{self, Label};
use ui::{Icon, Popover, Select, icon};

use super::{OverviewPage, add_button};

/// The kinds of cells that have a colour: as stored, an example, the "?" in it, and the text.
pub const KINDS: [(&str, &str, bool, &str); 5] = [
    ("n0", "-/-", false, "0 evaluaties"),
    ("n1", "1", false, "1 evaluatie"),
    ("n2", "1/2", false, "2 evaluaties"),
    ("pending", "1/", true, "ingediend bij mij"),
    ("pending_other", "1/", true, "ingediend bij collega"),
];

/// The colours of a kind, and that of its "?".
pub fn colours(kind: &str) -> (Label, gpui::Rgba) {
    let label = match kind {
        "n0" => theme::no_evaluation(),
        "n1" => theme::one_evaluation(),
        "n2" => theme::two_evaluations(),
        "pending" => return (theme::waits_for_me(), theme::waits_for_me_mark()),
        "pending_other" => {
            return (
                theme::waits_for_colleague(),
                theme::waits_for_colleague_mark(),
            );
        }
        _ => theme::empty(),
    };
    (label, label.text)
}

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

/// A box with a tick in it, in front of a text.
fn tick(is_on: bool) -> Div {
    let colour = if is_on {
        theme::primary()
    } else {
        theme::text_muted()
    };
    div()
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .border_1()
        .border_color(colour)
        .text_size(px(10.))
        .text_color(theme::sidebar_text_strong())
        .when(is_on, |tick| tick.bg(theme::primary()).child("✓"))
}

impl OverviewPage {
    pub(super) fn toolbar(&self, overview: &Overview, cx: &mut Context<Self>) -> Div {
        let active = self.filters.changed().len();
        let label = match active {
            0 => "Filters".into(),
            count => format!("Filters · {count}"),
        };
        let fold = small_button("Filters")
            .child(icon(Icon::Sliders, px(16.)).text_color(theme::text()))
            .child(label)
            .child(if self.is_compact { "▸" } else { "▾" })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_compact(cx)));
        let who = overview.who_choices(self.table).into_iter();
        let who = who.map(|(who, label)| (who, label.into())).collect();
        let who = self.select("wie", who, self.filters.who, cx, |filters, who| {
            filters.who = who;
        });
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
        let top = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(search)
            .child(who)
            .child(fold)
            .child(add_button("+ Student toevoegen", cx));
        div()
            .flex_none()
            .px(px(24.))
            .pt(px(20.))
            .pb(px(12.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(top)
            .when(!self.is_compact, |toolbar| {
                toolbar
                    .child(self.filter_line(overview, cx))
                    .child(self.legend_line(overview, cx))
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

    fn filter_line(&self, overview: &Overview, cx: &mut Context<Self>) -> Div {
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
            .on_click(cx.listener(|this, _, _, cx| this.filter(Filters::default(), cx)));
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
            .child(self.select(
                "groeperen",
                groupings.collect(),
                grouping,
                cx,
                |filters, grouping| filters.grouping = Some(grouping),
            ))
            .child(to_encourage)
            .when(!filters.changed().is_empty(), |line| line.child(clear))
    }

    /// The legend; a tick turns the colour of those cells on or off (spec 001, F23).
    fn legend_line(&self, overview: &Overview, cx: &mut Context<Self>) -> Div {
        let kinds: &[_] = match self.table {
            StudentTable::Overview => &KINDS,
            StudentTable::List => &[],
        };
        let items = kinds.iter().map(|&(kind, example, has_mark, label)| {
            let (colour, mark) = colours(kind);
            let example = div()
                .px(px(6.))
                .flex()
                .rounded(px(6.))
                .bg(colour.background)
                .text_color(colour.text)
                .child(example)
                .when(has_mark, |example| {
                    example.child(div().text_color(mark).child("?"))
                });
            div()
                .id(kind)
                .debug_selector(|| label.into())
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .child(tick(!self.has_colour_off(kind)))
                .child(example)
                .child(label)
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

    pub(super) fn has_colour_off(&self, kind: &str) -> bool {
        self.colours_off.iter().any(|off| off == kind)
    }

    /// Spec 001, F3. It stays open, to choose more than one column.
    fn column_menu(&self, overview: &Overview, cx: &mut Context<Self>) -> Popover {
        let columns = overview.all_columns(self.table).into_iter().map(|column| {
            let title = overview.column_title(column);
            (column, title, self.columns.contains(&column))
        });
        let columns: Vec<_> = columns.collect();
        let (page, table) = (cx.entity(), self.table);
        let button = small_button("Kolommen").child("Kolommen");
        Popover::new("kolommen", button, move |_, _, _| {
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
            div()
                .p(px(10.))
                .min_w(px(220.))
                .text_size(px(14.))
                .children(lines)
        })
        .right_aligned()
    }
}
