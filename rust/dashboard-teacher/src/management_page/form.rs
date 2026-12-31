//! Making or changing one item.

use domain::{
    DEFAULT_GUILD_COLOUR, GuildDetails, ListItem, ListKind, Lists, default_display_name, open_ict,
};
use gpui::prelude::*;
use gpui::{Context, Div, Entity, FontWeight, SharedString, Subscription, div, px};
use ui::{Emphasis, TextField, button, theme};

use super::{ManagementPage, View};
use crate::parts::{card, muted};

/// The label of a field, and an example.
type Field = (&'static str, &'static str);

const SEMESTER: [Field; 5] = [
    ("Semesternummer", "1 tot en met 8"),
    (
        "Osiris-code (niet verplicht)",
        "bijvoorbeeld TICT-OV1SE1-26",
    ),
    (
        "Minimum niveau toetsing (LEF)",
        "bijvoorbeeld 3 op 3, 7 op 2",
    ),
    ("Niveau KPM", "bijvoorbeeld Minimaal KPM op 1"),
    ("Beheersingsniveau", "bijvoorbeeld Taakgericht"),
];
const GUILD: [Field; 5] = [
    ("Code (2 of 3 letters)", "bijvoorbeeld FE of BIT"),
    ("Naam", "bijvoorbeeld Front-end gilde"),
    ("Beroepsrol", "bijvoorbeeld Front-end developer"),
    (
        "Beschrijving van de beroepsrol (niet verplicht)",
        "wat iemand in deze rol doet",
    ),
    ("Kleur", "bijvoorbeeld #909DB9"),
];
const SQUAD: [Field; 4] = [
    ("Nummer (niet verplicht, 1 of 2 cijfers)", "bijvoorbeeld 02"),
    ("Naam", "naam van het project"),
    (
        "Opdrachtgever (niet verplicht)",
        "naam van de opdrachtgever",
    ),
    (
        "Weergavenaam (in de overzichten)",
        "Opdrachtgever - Projectnaam (nummer)",
    ),
];
const COLOUR: usize = 4;
const DISPLAY_NAME: usize = 3;

pub(super) struct Form {
    kind: ListKind,
    id: Option<i64>,
    fields: Vec<Entity<TextField>>,
    /// The display name that was filled in for the user. Something else in the field is theirs.
    suggested: String,
    _typing: Vec<Subscription>,
}

impl Form {
    pub(super) fn new(kind: ListKind, cx: &mut Context<ManagementPage>) -> Self {
        let texts = match kind {
            ListKind::Guilds => vec!["", "", "", "", DEFAULT_GUILD_COLOUR],
            ListKind::Semesters | ListKind::Squads => vec![],
        };
        Self::with(kind, None, &texts, cx)
    }

    pub(super) fn edit(id: i64, item: &ListItem, cx: &mut Context<ManagementPage>) -> Self {
        let id = Some(id);
        match item {
            ListItem::Semester(semester) => {
                let number = semester.number.to_string();
                let texts = [
                    &*number,
                    &semester.osiris_code,
                    &semester.min_level,
                    &semester.kpm_level,
                    &semester.mastery,
                ];
                Self::with(ListKind::Semesters, id, &texts, cx)
            }
            ListItem::Guild(guild) => {
                let texts = [
                    &*guild.code,
                    &guild.name,
                    &guild.role_name,
                    &guild.description,
                    &guild.colour,
                ];
                Self::with(ListKind::Guilds, id, &texts, cx)
            }
            ListItem::Squad(squad) => {
                let texts = [
                    squad.number.as_deref().unwrap_or_default(),
                    &squad.name,
                    &squad.client,
                    &squad.display_name,
                ];
                Self::with(ListKind::Squads, id, &texts, cx)
            }
        }
    }

    fn with(
        kind: ListKind,
        id: Option<i64>,
        texts: &[&str],
        cx: &mut Context<ManagementPage>,
    ) -> Self {
        let places = labels(kind).iter().enumerate();
        let fields: Vec<_> = places
            .map(|(place, (_, hint))| {
                let text = texts.get(place).copied().unwrap_or_default().to_string();
                cx.new(|cx| {
                    let mut field = TextField::new(*hint, cx);
                    field.set_text(text, cx);
                    field
                })
            })
            .collect();
        let typing = match kind {
            ListKind::Squads => {
                let sources = fields[..DISPLAY_NAME].iter();
                sources
                    .map(|field| cx.observe(field, |page, _, cx| page.suggest_name(cx)))
                    .collect()
            }
            ListKind::Semesters | ListKind::Guilds => vec![],
        };
        Self {
            kind,
            id,
            fields,
            suggested: String::new(),
            _typing: typing,
        }
    }

    pub(super) fn id(&self) -> Option<i64> {
        self.id
    }

    pub(super) fn is_new(&self) -> bool {
        self.id.is_none()
    }

    /// The item, or what is wrong with it for the user.
    pub(super) fn checked(
        &self,
        lists: &Lists,
        cx: &Context<ManagementPage>,
    ) -> Result<ListItem, String> {
        let text = |place: usize| self.fields[place].read(cx).text();
        match self.kind {
            ListKind::Semesters => lists
                .check_semester(self.id, text(0), [text(1), text(2), text(3), text(4)])
                .map(ListItem::Semester),
            ListKind::Guilds => {
                let guild = GuildDetails {
                    code: text(0).into(),
                    name: text(1).into(),
                    role_name: text(2).into(),
                    description: text(3).into(),
                    colour: text(COLOUR).into(),
                };
                lists.check_guild(self.id, &guild).map(ListItem::Guild)
            }
            ListKind::Squads => lists
                .check_squad(self.id, text(0), text(1), text(2), text(DISPLAY_NAME))
                .map(ListItem::Squad),
        }
    }

    pub(super) fn drawn(&self, cx: &mut Context<ManagementPage>) -> Div {
        let fields = labels(self.kind).iter().zip(&self.fields);
        let fields = fields.map(|((label, _), field)| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(*label))
                .child(field.clone())
        });
        let moves = (self.kind == ListKind::Semesters && !self.is_new()).then(|| {
            muted("Wijzig je het nummer, dan verhuizen de studenten van dit semester mee.")
        });
        let colours = (self.kind == ListKind::Guilds).then(|| self.colours(cx));
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Cards, cx)));
        let save = button("Opslaan", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        card()
            .max_w(px(640.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(fields)
            .children(colours)
            .children(moves)
            .child(div().flex().gap(px(8.)).child(cancel).child(save))
    }

    /// The colours of LEF, to click on.
    fn colours(&self, cx: &mut Context<ManagementPage>) -> Div {
        let lef = open_ict(ListKind::Guilds).into_iter();
        let lef = lef.filter_map(|item| match item {
            ListItem::Guild(guild) => Some(guild.colour),
            ListItem::Semester(_) | ListItem::Squad(_) => None,
        });
        let chosen = self.fields[COLOUR].read(cx).text().trim().to_uppercase();
        let squares = std::iter::once(DEFAULT_GUILD_COLOUR.to_string())
            .chain(lef)
            .filter_map(|colour| {
                let shown = theme::stored(&colour)?;
                let name = SharedString::from(colour);
                let field = self.fields[COLOUR].clone();
                let selector = name.to_string();
                let square = div()
                    .id(name.clone())
                    .debug_selector(move || selector)
                    .size(px(32.))
                    .rounded(px(8.))
                    .border_2()
                    .border_color(if *name == *chosen {
                        theme::text()
                    } else {
                        theme::border()
                    })
                    .bg(shown)
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        field.update(cx, |field, cx| field.set_text(name.clone(), cx));
                        cx.notify();
                    }));
                Some(square)
            });
        div().flex().gap(px(6.)).children(squares)
    }
}

impl ManagementPage {
    /// Spec 012, F11: the display name follows the other fields until the user changes it.
    fn suggest_name(&mut self, cx: &mut Context<Self>) {
        let View::Form(form) = &mut self.view else {
            return;
        };
        let [number, name, client, shown] = &form.fields[..] else {
            return;
        };
        if *shown.read(cx).text() != *form.suggested {
            return;
        }
        let text = |field: &Entity<TextField>| field.read(cx).text().to_string();
        let name = text(name);
        let suggested = if name.trim().is_empty() {
            String::new()
        } else {
            default_display_name(&text(number), &name, &text(client))
        };
        // Moving the cursor is a change of the field too.
        if suggested != form.suggested {
            form.suggested = suggested.clone();
            shown.update(cx, |field, cx| field.set_text(suggested, cx));
        }
    }
}

fn labels(kind: ListKind) -> &'static [Field] {
    match kind {
        ListKind::Semesters => &SEMESTER,
        ListKind::Guilds => &GUILD,
        ListKind::Squads => &SQUAD,
    }
}
