//! The lists of Open-ICT, from the tables in `docs/`, the one source.

use super::{
    DEFAULT_GUILD_COLOUR, GuildDetails, ListItem, ListKind, Semester, SquadDetails,
    default_display_name, with_number,
};

const GUILDS: &str = include_str!("../../../../../docs/gildes-openict.md");
const SQUADS: &str = include_str!("../../../../../docs/openict-projecten.md");
const PROGRESS: &str = include_str!("../../../../../docs/voortgangsregels.md");
const GUILD_MASTERS: &str = include_str!("../../../../../docs/gildemeesters-sept2026.md");
const SEMESTERS: &str = "## Toetsprogramma: eisen per semester";

pub fn open_ict(kind: ListKind) -> Vec<ListItem> {
    match kind {
        ListKind::Semesters => {
            let start = PROGRESS.find(SEMESTERS).unwrap_or(PROGRESS.len());
            let part = PROGRESS[start..].lines().skip(1);
            let part = part.take_while(|line| !line.starts_with("## "));
            part.filter_map(semester).map(ListItem::Semester).collect()
        }
        ListKind::Guilds => GUILDS
            .lines()
            .filter_map(guild)
            .map(ListItem::Guild)
            .collect(),
        ListKind::Squads => SQUADS
            .lines()
            .filter_map(squad)
            .map(ListItem::Squad)
            .collect(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuildMasterPreset {
    pub first_name: &'static str,
    pub last_name: &'static str,
    /// The code.
    pub guild: &'static str,
}

/// The guild masters of September 2026 (spec 006, F11 and F22).
pub fn open_ict_guild_masters() -> Vec<GuildMasterPreset> {
    let rows = GUILD_MASTERS.lines().filter_map(cells);
    // Below the header and the line under it.
    let rows = rows.skip(2);
    rows.map(|[first_name, last_name, guild]| GuildMasterPreset {
        first_name,
        last_name,
        guild,
    })
    .collect()
}

fn cells<const N: usize>(line: &str) -> Option<[&str; N]> {
    let row = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let cells: Vec<&str> = row.split('|').map(str::trim).collect();
    cells.try_into().ok()
}

/// "| **FE** | Front-end gilde | Front-end developer | `#D35400` |"
fn guild(line: &str) -> Option<GuildDetails> {
    let [code, name, role_name, colour] = cells(line)?;
    let code = code.strip_prefix("**")?.strip_suffix("**")?;
    let colour = Some(colour.trim_matches('`')).filter(|colour| !colour.is_empty());
    Some(GuildDetails {
        code: code.into(),
        name: name.into(),
        role_name: role_name.into(),
        description: String::new(),
        colour: colour.unwrap_or(DEFAULT_GUILD_COLOUR).into(),
    })
}

/// "| 02 | Gamified Learning | Condor Arnhem OT | Condor - Gamified learning |"
fn squad(line: &str) -> Option<SquadDetails> {
    let [number, name, client, short] = cells(line)?;
    number.parse::<u8>().ok()?;
    let display_name = if short.is_empty() {
        default_display_name(number, name, client)
    } else {
        with_number(short.into(), number)
    };
    Some(SquadDetails {
        number: Some(number.into()),
        name: name.into(),
        client: client.into(),
        display_name,
    })
}

/// "| 3 | Probleem | TICT-OV2SE3-26 | 4 op 2, 6 op 1 | Minimaal KPM op 1 | |" (spec 009, F6)
fn semester(line: &str) -> Option<Semester> {
    let [number, assignment, code, min_level, kpm_level, _] = cells(line)?;
    Some(Semester {
        number: number.parse().ok()?,
        // Without "(keuze, minor)".
        osiris_code: code.split(' ').next()?.into(),
        min_level: min_level.into(),
        kpm_level: kpm_level.into(),
        mastery: format!("{assignment}gericht"),
    })
}
