//! One list-settings layout — its tabs, sections and rows — that every client draws (ADEV-528).
//!
//! List settings differed between iOS and web (Jon, 2026-12-02). iOS had the better tab order but
//! fewer features, and adding board rows or board columns worked on neither. So the ORDER and the
//! SHAPE live here, and each shell draws them natively, the way [`super::detail`] and
//! [`super::sidebar`] already work. Like them it returns no English: every label is a
//! string-catalog key, and every control is a kind the shell knows how to draw.
//!
//! A **core-first** contract (`contracts/fixtures/list-settings.json`): there was no single
//! client to export it from, because the point is that the clients disagreed.
//!
//! ## Tabs, in order (Jon picked iOS's order)
//!
//! 1. **Filters**, only where the platform asks for a tab. iOS and Mac do. Web keeps its toolbar
//!    popover.
//! 2. **Members**, for everyone.
//! 3. **Insights**, except on a saved filter, which holds no tasks of its own to measure.
//! 4. **Admin**, for editors only.
//! 5. **Project & Agents**, for editors only, and always last. It replaces web's "Agents" tab.
//!
//! ## Gates
//!
//! A section whose gate fails is left out rather than drawn disabled:
//!
//! - **Board columns** and **board rows** need a board, and a board needs a project.
//! - **Connected services** and **How ideas are judged** read the project's connectors and
//!   settings, so they need a project. Web's `useProjectSources` draws nothing without one.
//! - **Goals & guardrails** is offered with or without a project. Saving the first goal on a
//!   list in no project creates the project (ADEV-476).
//! - In no project, the Project section offers to create one in place of the project, board and
//!   key rows (ADEV-476).
//! - A **saved filter** is a query, not a place. It has no external sync and no project, so its
//!   Admin tab drops External sync and it has no Project & Agents tab.
//!
//! ## A list and a project (ADEV-1686)
//!
//! A list and a project are two sources for one pattern: what one has, the other has, unless this
//! table says why not (Jon, 2027-01-01; `docs/CONTRACTS.md`). So there is **one table**, [`TABLE`],
//! asked with [`SettingsFor`], and every tab, section and row in it states a [`Serves`]: both, list
//! only, or project only, the last two with their reason. It is a required field, so a new section
//! cannot be added without deciding. [`PARTS`] does the same for what is inside the Members and
//! AI agent sections: people, shared agents, the reader's own agents, and which agents are alive.
//! [`one_sided`] lists every difference with its reason.
//!
//! ## Connecting a service
//!
//! [`source_offering`] is web's `useProjectSources` offering rule (ADEV-475) as data. It answers
//! which services may be connected for each kind of source, and whether a custom endpoint may be.
//! [`connect_fields`] says what a connection asks for. This lets iOS and Mac connect a new service,
//! not only pick one that already exists.

use serde::{Deserialize, Serialize};

/// What kind of list the settings are for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ListKind {
    #[default]
    Regular,
    /// A virtual list, a saved filter: a query, not a place.
    SavedFilter,
    /// A board column's own list.
    Status,
}

/// What the settings are for (ADEV-1686). A list and a project are two sources for one pattern.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum SettingsFor {
    /// Also what a request that does not say is for, as every request before ADEV-1686.
    #[default]
    List,
    Project,
}

/// Everything the layout depends on. The rules door takes it as is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSettingsInput {
    #[serde(default)]
    pub settings_for: SettingsFor,
    /// Ignored for a project, as `in_project` is.
    #[serde(default)]
    pub list_kind: ListKind,
    #[serde(default)]
    pub in_project: bool,
    /// Whether the project, or the list's project, shows a board. Ignored for a list in no project.
    #[serde(default)]
    pub has_board: bool,
    /// [`crate::permissions`]' answer for this reader. Without it there is no Admin and no
    /// Project & Agents tab.
    #[serde(default)]
    pub can_edit_settings: bool,
    /// The platform's choice: iOS and Mac draw Filters as a tab, web as a toolbar popover.
    #[serde(default)]
    pub filters_as_tab: bool,
}

/// The control a row is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    Text,
    MultilineText,
    Image,
    Color,
    Toggle,
    /// Choose one from options the shell already has (projects, models, windows).
    Picker,
    /// A value shown read-only, with a copy action.
    CopyValue,
    Action,
    /// An action that destroys something, drawn as such and confirmed first.
    DestructiveAction,
    /// A whole editor the shell draws natively. `id` names which one, and `operations` and
    /// `fields` say what it must offer.
    Editor,
}

/// One row of a section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SettingsRow {
    /// Stable id the shell switches on, such as `boardColumns`. Never shown.
    pub id: &'static str,
    pub kind: RowKind,
    /// The label's catalog key, or `None` when the section's title already labels it (an editor
    /// that fills its section).
    pub title_key: Option<&'static str>,
    /// What an editor must let the reader do, in the order it offers them.
    pub operations: Vec<&'static str>,
    /// The fields an editor edits for each item, in order.
    pub fields: Vec<&'static str>,
}

/// One section of a tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SettingsSection {
    pub id: &'static str,
    /// `None` for a tab that is one editor, whose tab title says it all.
    pub title_key: Option<&'static str>,
    pub rows: Vec<SettingsRow>,
}

/// One tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SettingsTab {
    pub id: &'static str,
    pub title_key: &'static str,
    pub sections: Vec<SettingsSection>,
}

/// The whole layout, tabs in the order they are drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ListSettingsLayout {
    pub tabs: Vec<SettingsTab>,
}

/// Which settings an entry of the table is in: a list's, a project's, or both (ADEV-1686).
///
/// **Every tab, section, row and part states one.** There is no default and no `Option`, so an entry
/// that has not decided does not compile, and an entry in only one of the two says why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Serves {
    Both,
    ListOnly(&'static str),
    ProjectOnly(&'static str),
}

impl Serves {
    fn includes(self, settings_for: SettingsFor) -> bool {
        match self {
            Serves::Both => true,
            Serves::ListOnly(_) => settings_for == SettingsFor::List,
            Serves::ProjectOnly(_) => settings_for == SettingsFor::Project,
        }
    }
}

/// When an entry is offered, past whose settings they are.
type Gate = fn(&ListSettingsInput) -> bool;

struct TabEntry {
    id: &'static str,
    serves: Serves,
    when: Gate,
    title_key: &'static str,
    sections: &'static [SectionEntry],
}

struct SectionEntry {
    id: &'static str,
    serves: Serves,
    when: Gate,
    title_key: Option<&'static str>,
    rows: &'static [RowEntry],
}

struct RowEntry {
    id: &'static str,
    serves: Serves,
    when: Gate,
    kind: RowKind,
    title_key: Option<&'static str>,
    operations: &'static [&'static str],
    fields: &'static [&'static str],
}

fn always(_: &ListSettingsInput) -> bool {
    true
}

fn is_a_place(input: &ListSettingsInput) -> bool {
    input.list_kind != ListKind::SavedFilter
}

fn in_project(input: &ListSettingsInput) -> bool {
    input.in_project
}

fn has_board(input: &ListSettingsInput) -> bool {
    input.in_project && input.has_board
}

const fn row(
    id: &'static str,
    serves: Serves,
    kind: RowKind,
    title_key: Option<&'static str>,
) -> RowEntry {
    RowEntry {
        id,
        serves,
        when: always,
        kind,
        title_key,
        operations: &[],
        fields: &[],
    }
}

/// An editor that fills its section, so the section's title is its label.
const fn editor(
    id: &'static str,
    serves: Serves,
    operations: &'static [&'static str],
    fields: &'static [&'static str],
) -> RowEntry {
    RowEntry {
        id,
        serves,
        when: always,
        kind: RowKind::Editor,
        title_key: None,
        operations,
        fields,
    }
}

/// What a goal is edited as: its description, then where its number comes from, then the number.
pub const GOAL_FIELDS: [&str; 7] = [
    "description",
    "metricSource",
    "metricKey",
    "direction",
    "target",
    "targetDate",
    "current",
];

/// What a guardrail is edited as.
pub const GUARDRAIL_FIELDS: [&str; 3] = ["statement", "enforcement", "metricLimit"];

/// The editors that manage an ordered collection offer these.
const ORDERED: [&str; 4] = ["add", "rename", "reorder", "remove"];

/// The one table, in the order it is drawn.
static TABLE: &[TabEntry] = &[
    TabEntry {
        id: "filters",
        serves: Serves::ListOnly(
            "A project's sort and filters are the reader's own and open from the funnel in its \
             header (surfaceHeader); a list has no funnel.",
        ),
        when: |input| input.filters_as_tab,
        title_key: "list_settings.tab.filters",
        sections: &[SectionEntry {
            id: "filters",
            serves: Serves::Both,
            when: always,
            title_key: None,
            rows: &[editor("filters", Serves::Both, &[], &[])],
        }],
    },
    TabEntry {
        id: "members",
        serves: Serves::Both,
        when: always,
        title_key: "list_settings.tab.members",
        // What the editor holds is `PARTS`.
        sections: &[SectionEntry {
            id: "members",
            serves: Serves::Both,
            when: always,
            title_key: None,
            rows: &[editor("members", Serves::Both, &[], &[])],
        }],
    },
    TabEntry {
        id: "insights",
        serves: Serves::ListOnly(
            "Insights measure the tasks of one list; nothing measures a whole project yet.",
        ),
        when: is_a_place,
        title_key: "list_settings.tab.insights",
        sections: &[SectionEntry {
            id: "insights",
            serves: Serves::Both,
            when: always,
            title_key: None,
            rows: &[editor("insights", Serves::Both, &[], &[])],
        }],
    },
    TabEntry {
        id: "admin",
        serves: Serves::Both,
        when: |input| input.can_edit_settings,
        title_key: "list_settings.tab.admin",
        sections: &[
            SectionEntry {
                id: "nameAndDescription",
                serves: Serves::Both,
                when: always,
                title_key: Some("list_settings.section.name_and_description"),
                rows: &[
                    row(
                        "name",
                        Serves::Both,
                        RowKind::Text,
                        Some("list_settings.row.name"),
                    ),
                    // Moved here from web's Agents tab, where it was "Agent instructions".
                    row(
                        "description",
                        Serves::ListOnly(
                            "A list's description is what its agents are told. A project's is \
                             stored but was taken out of its settings (ADEV-477).",
                        ),
                        RowKind::MultilineText,
                        Some("list_settings.row.description"),
                    ),
                ],
            },
            SectionEntry {
                id: "appearance",
                serves: Serves::Both,
                when: always,
                title_key: Some("list_settings.section.appearance"),
                rows: &[
                    row(
                        "image",
                        Serves::ListOnly("A project has a color and no picture."),
                        RowKind::Image,
                        Some("list_settings.row.image"),
                    ),
                    row(
                        "color",
                        Serves::Both,
                        RowKind::Color,
                        Some("list_settings.row.color"),
                    ),
                ],
            },
            SectionEntry {
                id: "defaultTaskSettings",
                serves: Serves::ListOnly(
                    "A new task takes its defaults from the list it is added to.",
                ),
                when: always,
                title_key: Some("list_settings.section.default_task_settings"),
                // The pickers themselves are `listDefaultPicks`.
                rows: &[editor("defaultTaskSettings", Serves::Both, &[], &[])],
            },
            SectionEntry {
                id: "externalSync",
                serves: Serves::ListOnly("A service syncs with one list, never with a project."),
                when: is_a_place,
                title_key: Some("list_settings.section.external_sync"),
                rows: &[editor("externalSync", Serves::Both, &[], &[])],
            },
            SectionEntry {
                id: "recentlyCompleted",
                serves: Serves::ListOnly(
                    "How long finished tasks stay in view is stored on each list.",
                ),
                when: always,
                title_key: Some("list_settings.section.recently_completed"),
                rows: &[row(
                    "recentlyCompleted",
                    Serves::Both,
                    RowKind::Picker,
                    None,
                )],
            },
            SectionEntry {
                id: "listId",
                serves: Serves::ListOnly("It is the list's own id, which agents are pointed at."),
                when: always,
                title_key: Some("list_settings.section.list_id"),
                rows: &[row("listId", Serves::Both, RowKind::CopyValue, None)],
            },
            SectionEntry {
                id: "projectLists",
                serves: Serves::ProjectOnly("A project is a group of lists; a list holds none."),
                when: always,
                title_key: Some("list_settings.section.project_lists"),
                rows: &[editor(
                    "projectLists",
                    Serves::Both,
                    &["add", "remove"],
                    &[],
                )],
            },
            SectionEntry {
                id: "dangerZone",
                serves: Serves::Both,
                when: always,
                title_key: Some("list_settings.section.danger_zone"),
                rows: &[
                    row(
                        "deleteList",
                        Serves::ListOnly("It deletes the list. A project has deleteProject."),
                        RowKind::DestructiveAction,
                        Some("list_settings.row.delete_list"),
                    ),
                    row(
                        "deleteProject",
                        Serves::ProjectOnly(
                            "It deletes the project and keeps its lists. A list has deleteList.",
                        ),
                        RowKind::DestructiveAction,
                        Some("list_settings.row.delete_project"),
                    ),
                ],
            },
        ],
    },
    TabEntry {
        id: "projectAgents",
        serves: Serves::Both,
        when: |input| input.can_edit_settings && is_a_place(input),
        title_key: "list_settings.tab.project_agents",
        sections: &[
            SectionEntry {
                id: "project",
                serves: Serves::Both,
                when: always,
                title_key: Some("list_settings.section.project"),
                rows: &[
                    RowEntry {
                        when: in_project,
                        ..row(
                            "project",
                            Serves::ListOnly("It picks the project a list is in."),
                            RowKind::Picker,
                            Some("list_settings.row.project"),
                        )
                    },
                    RowEntry {
                        when: in_project,
                        ..row(
                            "board",
                            Serves::ListOnly("Each list turns its own board on or off."),
                            RowKind::Toggle,
                            Some("list_settings.row.board"),
                        )
                    },
                    RowEntry {
                        when: in_project,
                        ..row(
                            "projectKey",
                            Serves::Both,
                            RowKind::Text,
                            Some("list_settings.row.project_key"),
                        )
                    },
                    RowEntry {
                        when: |input| !input.in_project,
                        ..row(
                            "createProject",
                            Serves::ListOnly("A project is one already."),
                            RowKind::Action,
                            Some("list_settings.row.create_project"),
                        )
                    },
                ],
            },
            SectionEntry {
                id: "boardColumns",
                serves: Serves::Both,
                when: has_board,
                title_key: Some("list_settings.section.board_columns"),
                rows: &[editor("boardColumns", Serves::Both, &ORDERED, &[])],
            },
            SectionEntry {
                id: "boardRows",
                serves: Serves::Both,
                when: has_board,
                title_key: Some("list_settings.section.board_rows"),
                // A swimlane is a list, named elsewhere: there is nothing to rename here.
                rows: &[editor(
                    "boardRows",
                    Serves::Both,
                    &["add", "reorder", "remove"],
                    &[],
                )],
            },
            SectionEntry {
                id: "goals",
                serves: Serves::Both,
                when: always,
                title_key: Some("list_settings.section.goals"),
                rows: &[
                    editor("goals", Serves::Both, &["add", "remove"], &GOAL_FIELDS),
                    editor(
                        "guardrails",
                        Serves::Both,
                        &["add", "remove"],
                        &GUARDRAIL_FIELDS,
                    ),
                ],
            },
            SectionEntry {
                id: "connectedServices",
                serves: Serves::Both,
                when: in_project,
                title_key: Some("list_settings.section.connected_services"),
                rows: &[editor(
                    "connectedServices",
                    Serves::Both,
                    &["connect", "test", "remove"],
                    &[],
                )],
            },
            SectionEntry {
                id: "ideas",
                serves: Serves::Both,
                when: in_project,
                title_key: Some("list_settings.section.ideas"),
                rows: &[editor("ideas", Serves::Both, &[], &[])],
            },
            SectionEntry {
                id: "aiAgent",
                serves: Serves::Both,
                when: always,
                title_key: Some("list_settings.section.ai_agent"),
                // Which agents are alive is drawn here too, from `PARTS`.
                rows: &[
                    row(
                        "model",
                        Serves::Both,
                        RowKind::Picker,
                        Some("list_settings.row.model"),
                    ),
                    row(
                        "repository",
                        Serves::Both,
                        RowKind::Picker,
                        Some("list_settings.row.repository"),
                    ),
                ],
            },
            SectionEntry {
                id: "agentPolicy",
                serves: Serves::Both,
                when: always,
                title_key: Some("list_settings.section.agent_policy"),
                rows: &[editor("agentPolicy", Serves::Both, &[], &[])],
            },
        ],
    },
];

/// The input as the gates read it. A project is in itself, and is never a saved filter.
fn settled(input: ListSettingsInput) -> ListSettingsInput {
    match input.settings_for {
        SettingsFor::List => input,
        SettingsFor::Project => ListSettingsInput {
            list_kind: ListKind::Regular,
            in_project: true,
            ..input
        },
    }
}

/// The tabs, sections and rows of a list's or a project's settings, in the order every client draws
/// them.
pub fn layout(input: ListSettingsInput) -> ListSettingsLayout {
    let input = settled(input);
    let shown = |serves: Serves, when: Gate| serves.includes(input.settings_for) && when(&input);
    let rows = |section: &SectionEntry| -> Vec<SettingsRow> {
        section
            .rows
            .iter()
            .filter(|row| shown(row.serves, row.when))
            .map(|row| SettingsRow {
                id: row.id,
                kind: row.kind,
                title_key: row.title_key,
                operations: row.operations.to_vec(),
                fields: row.fields.to_vec(),
            })
            .collect()
    };
    let sections = |tab: &TabEntry| -> Vec<SettingsSection> {
        tab.sections
            .iter()
            .filter(|section| shown(section.serves, section.when))
            .map(|section| SettingsSection {
                id: section.id,
                title_key: section.title_key,
                rows: rows(section),
            })
            .collect()
    };
    ListSettingsLayout {
        tabs: TABLE
            .iter()
            .filter(|tab| shown(tab.serves, tab.when))
            .map(|tab| SettingsTab {
                id: tab.id,
                title_key: tab.title_key,
                sections: sections(tab),
            })
            .collect(),
    }
}

/// Every input the layout can be asked about, for anything that needs every key it can return.
pub fn every_input() -> Vec<ListSettingsInput> {
    let mut inputs = Vec::new();
    for (settings_for, list_kind) in [
        (SettingsFor::List, ListKind::Regular),
        (SettingsFor::List, ListKind::SavedFilter),
        (SettingsFor::List, ListKind::Status),
        (SettingsFor::Project, ListKind::Regular),
    ] {
        for bits in 0..16u8 {
            inputs.push(ListSettingsInput {
                settings_for,
                list_kind,
                in_project: bits & 1 != 0,
                has_board: bits & 2 != 0,
                can_edit_settings: bits & 4 != 0,
                filters_as_tab: bits & 8 != 0,
            });
        }
    }
    inputs
}

// ── What is inside two of the sections (ADEV-1686) ───────────────────────────────────────────

/// What [`parts`] depends on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SettingsPartsInput {
    pub settings_for: SettingsFor,
    pub list_kind: ListKind,
    pub can_edit_settings: bool,
    /// May this reader change the tasks here? Then they may bring their own agents (ADEV-1381).
    pub can_edit_tasks: bool,
}

/// One part of a section: a block inside it that is the same for a list and a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SettingsPart {
    /// The [`SettingsSection::id`] it is drawn in.
    pub section: &'static str,
    pub id: &'static str,
    pub title_key: &'static str,
}

struct PartEntry {
    part: SettingsPart,
    serves: Serves,
    when: fn(&SettingsPartsInput) -> bool,
}

/// What the Members editor holds, and the one part of AI agent that is not a row.
///
/// Not sections or rows of [`TABLE`], because that would change the answer clients already draw a
/// list from.
static PARTS: &[PartEntry] = &[
    PartEntry {
        // Who is in it, and what the reader may do to them: `listRoster` and `projectPeople`.
        part: SettingsPart {
            section: "members",
            id: "people",
            title_key: "list_settings.tab.members",
        },
        serves: Serves::Both,
        when: |_| true,
    },
    PartEntry {
        part: SettingsPart {
            section: "members",
            id: "sharedAgents",
            title_key: "list_settings.part.shared_agents",
        },
        serves: Serves::Both,
        when: |input| input.can_edit_settings,
    },
    PartEntry {
        part: SettingsPart {
            section: "members",
            id: "ownAgents",
            title_key: "list_settings.part.own_agents",
        },
        serves: Serves::Both,
        when: |input| input.can_edit_tasks && input.list_kind != ListKind::SavedFilter,
    },
    PartEntry {
        part: SettingsPart {
            section: "members",
            id: "privacy",
            title_key: "list_settings.part.privacy",
        },
        serves: Serves::ListOnly("A list can be public. A project never is: it has only people."),
        when: |input| input.can_edit_settings,
    },
    PartEntry {
        part: SettingsPart {
            section: "aiAgent",
            id: "agentsAlive",
            title_key: "list_settings.part.agents_alive",
        },
        serves: Serves::Both,
        when: |input| input.can_edit_settings && input.list_kind != ListKind::SavedFilter,
    },
];

/// What is inside the Members and AI agent sections, in the order it is drawn.
pub fn parts(input: SettingsPartsInput) -> Vec<SettingsPart> {
    let input = match input.settings_for {
        SettingsFor::List => input,
        SettingsFor::Project => SettingsPartsInput {
            list_kind: ListKind::Regular,
            ..input
        },
    };
    PARTS
        .iter()
        .filter(|entry| entry.serves.includes(input.settings_for) && (entry.when)(&input))
        .map(|entry| entry.part)
        .collect()
}

/// An entry only one of the two has, and why. The fixture carries these, so a client's own test can
/// tell an allowed difference from a forgotten one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OneSided {
    /// The ids down to it, such as `admin/dangerZone/deleteList`. A part is `<section>:<part>`.
    pub path: String,
    pub only_for: SettingsFor,
    pub reason: &'static str,
}

/// Everything a list's settings have and a project's do not, or the other way round.
pub fn one_sided() -> Vec<OneSided> {
    let mut found = Vec::new();
    let mut note = |path: String, serves: Serves| {
        let (only_for, reason) = match serves {
            Serves::Both => return,
            Serves::ListOnly(reason) => (SettingsFor::List, reason),
            Serves::ProjectOnly(reason) => (SettingsFor::Project, reason),
        };
        found.push(OneSided {
            path,
            only_for,
            reason,
        });
    };
    for tab in TABLE {
        note(tab.id.to_string(), tab.serves);
        for section in tab.sections {
            note(format!("{}/{}", tab.id, section.id), section.serves);
            for row in section.rows {
                note(format!("{}/{}/{}", tab.id, section.id, row.id), row.serves);
            }
        }
    }
    for entry in PARTS {
        note(
            format!("{}:{}", entry.part.section, entry.part.id),
            entry.serves,
        );
    }
    found
}

/// The words inside the `ideas` editor, "How ideas are judged" (ADEV-591): the on/off switch and
/// its description, the seven thresholds in the order [`TradeoffOverride`] lists them, the goal
/// priority order and its move up/down and reset actions, and the inherited/default wording a
/// field shows when it follows the project. Web's `OrchestrationPolicySection` is the source.
///
/// [`TradeoffOverride`]: crate::tradeoff::TradeoffOverride
pub const IDEAS_KEYS: [&str; 16] = [
    "list_settings.ideas.switch",
    "list_settings.ideas.help",
    "list_settings.ideas.risk_review_at",
    "list_settings.ideas.risk_refuse_at",
    "list_settings.ideas.guardrail_review_at",
    "list_settings.ideas.guardrail_refuse_at",
    "list_settings.ideas.confidence_below",
    "list_settings.ideas.experiment_risk_at_least",
    "list_settings.ideas.min_confidence_to_act",
    "list_settings.ideas.goal_order",
    "list_settings.ideas.goal_order_help",
    "list_settings.ideas.goal_order_reset",
    "list_settings.ideas.move_up",
    "list_settings.ideas.move_down",
    "list_settings.ideas.inherited",
    "list_settings.ideas.default",
];

/// The words inside the `connectedServices` editor (ADEV-591): a heading for each kind of source,
/// the custom endpoint's name, and the labels of the two fields [`connect_fields`] asks for.
pub const SERVICES_KEYS: [&str; 6] = [
    "list_settings.services.kind.metric",
    "list_settings.services.kind.experiment",
    "list_settings.services.kind.estimator",
    "list_settings.services.custom",
    "list_settings.services.endpoint_url",
    "list_settings.services.credential",
];

/// The nine autonomy fields of the `agentPolicy` editor, in the order it draws them, each with the
/// key of its label (ADEV-593; web's `orchestrationPolicy.action.*`). The ids are the wire's
/// `autonomy` names, `migrateAdditive` and `migrateDestructive` being the two halves of `migrate`.
pub const AGENT_POLICY_ACTIONS: [(&str, &str); 9] = [
    ("merge", "list_settings.agent_policy.action.merge"),
    ("deploy", "list_settings.agent_policy.action.deploy"),
    (
        "migrateAdditive",
        "list_settings.agent_policy.action.migrate_additive",
    ),
    (
        "migrateDestructive",
        "list_settings.agent_policy.action.migrate_destructive",
    ),
    ("release", "list_settings.agent_policy.action.release"),
    ("spend", "list_settings.agent_policy.action.spend"),
    (
        "promoteIdea",
        "list_settings.agent_policy.action.promote_idea",
    ),
    (
        "experimentStart",
        "list_settings.agent_policy.action.experiment_start",
    ),
    (
        "experimentStop",
        "list_settings.agent_policy.action.experiment_stop",
    ),
];

/// The words inside the `agentPolicy` editor besides the nine action labels (ADEV-593): the
/// Autonomy preset control and its help, what a field shows when it follows the project or the
/// default, the project/list scopes, routing, the three answers an action can have, and who is
/// asked. Web's `orchestrationPolicy.*` is the source. The trade-off half of the policy is
/// [`IDEAS_KEYS`].
pub const AGENT_POLICY_KEYS: [&str; 27] = [
    "list_settings.agent_policy.preset.label",
    "list_settings.agent_policy.preset.person",
    "list_settings.agent_policy.preset.ask",
    "list_settings.agent_policy.preset.own",
    "list_settings.agent_policy.preset.custom",
    "list_settings.agent_policy.preset.help",
    "list_settings.agent_policy.follows_project",
    "list_settings.agent_policy.changed_for_list",
    "list_settings.agent_policy.change_for_list",
    "list_settings.agent_policy.help",
    "list_settings.agent_policy.save_failed",
    "list_settings.agent_policy.default",
    "list_settings.agent_policy.inherit",
    "list_settings.agent_policy.line",
    "list_settings.agent_policy.effective",
    "list_settings.agent_policy.scope.project",
    "list_settings.agent_policy.scope.project_help",
    "list_settings.agent_policy.scope.list",
    "list_settings.agent_policy.scope.list_help",
    "list_settings.agent_policy.routing.label",
    "list_settings.agent_policy.routing.any_agent",
    "list_settings.agent_policy.autonomy.allowed",
    "list_settings.agent_policy.autonomy.ask",
    "list_settings.agent_policy.autonomy.never",
    "list_settings.agent_policy.escalation.label",
    "list_settings.agent_policy.escalation.list_owner",
    "list_settings.agent_policy.escalation.task_creator",
];

/// Every catalog key [`layout`] can return, sorted and without repeats.
pub fn keys() -> Vec<&'static str> {
    let mut keys = std::collections::BTreeSet::new();
    keys.extend(AGENT_POLICY_KEYS);
    keys.extend(AGENT_POLICY_ACTIONS.iter().map(|(_, key)| *key));
    keys.extend(IDEAS_KEYS);
    keys.extend(SERVICES_KEYS);
    keys.extend(PARTS.iter().map(|entry| entry.part.title_key));
    for input in every_input() {
        for tab in layout(input).tabs {
            keys.insert(tab.title_key);
            for section in tab.sections {
                keys.extend(section.title_key);
                keys.extend(section.rows.iter().filter_map(|row| row.title_key));
            }
        }
    }
    keys.into_iter().collect()
}

// ── Connecting a service (ADEV-475) ──────────────────────────────────────────────────────────

/// The service key of a custom endpoint, which asks for a URL and may take a secret.
pub const CUSTOM_SERVICE: &str = "custom";

/// The estimator every deployment has. It needs no connector, so it is never offered.
pub const BUILTIN_ESTIMATOR: &str = "builtin";

/// A service a source may be connected to, as `/api/v1/capabilities` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SourceService {
    pub key: String,
    pub name: String,
}

/// `goalSignals` from `/api/v1/capabilities`. Anything missing or malformed offers nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct GoalSignals {
    #[serde(default)]
    pub metric_sources: Option<Vec<SourceService>>,
    #[serde(default)]
    pub experiment_sources: Option<Vec<SourceService>>,
    #[serde(default)]
    pub estimators: Option<Vec<SourceService>>,
    #[serde(default)]
    pub custom_endpoints: Option<bool>,
}

/// What a project may connect, by kind of source.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SourcesOffering {
    pub metric: Vec<SourceService>,
    pub experiment: Vec<SourceService>,
    pub estimator: Vec<SourceService>,
    pub custom_endpoints: bool,
}

/// Web's `useProjectSources` offering: each kind's services as the server lists them, minus the
/// built-in estimator, and a custom endpoint only when the server says `true`.
pub fn source_offering(signals: &GoalSignals) -> SourcesOffering {
    let list = |services: &Option<Vec<SourceService>>| services.clone().unwrap_or_default();
    SourcesOffering {
        metric: list(&signals.metric_sources),
        experiment: list(&signals.experiment_sources),
        estimator: list(&signals.estimators)
            .into_iter()
            .filter(|service| service.key != BUILTIN_ESTIMATOR)
            .collect(),
        custom_endpoints: signals.custom_endpoints == Some(true),
    }
}

/// What connecting a service asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ConnectFields {
    /// Fields that must be filled before connecting.
    pub required: Vec<&'static str>,
    /// Fields that may be left empty. A credential is sent once and never read back.
    pub optional: Vec<&'static str>,
}

/// A registry service asks for nothing. A custom endpoint asks for its URL and may take a secret.
pub fn connect_fields(service_key: &str) -> ConnectFields {
    if service_key == CUSTOM_SERVICE {
        ConnectFields {
            required: vec!["endpointUrl"],
            optional: vec!["credential"],
        }
    } else {
        ConnectFields {
            required: Vec::new(),
            optional: Vec::new(),
        }
    }
}

// ── Which way is better (ADEV-595) ───────────────────────────────────────────────────────────

/// Which way a goal's metric is better. Serialises as web's `GoalMetric["direction"]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum GoalDirection {
    Up,
    Down,
}

/// Web's `inferDirection` (`ProjectGoalsEditor.tsx`): which way is better, from the target against
/// the reading. With no reading yet, or a reading equal to the target, it stays as it was
/// (`up` when it was never set); otherwise `down` when the target is below the reading.
pub fn infer_goal_direction(
    target: f64,
    current: Option<f64>,
    previous: Option<GoalDirection>,
) -> GoalDirection {
    match current {
        Some(current) if current != target => {
            if target < current {
                GoalDirection::Down
            } else {
                GoalDirection::Up
            }
        }
        _ => previous.unwrap_or(GoalDirection::Up),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADEV-595: web's `inferDirection` cases (tests/components/project-goals-cards-adev-367).
    #[test]
    fn adev_595_goal_direction_follows_web() {
        use GoalDirection::{Down, Up};
        assert_eq!(infer_goal_direction(0.0, Some(3.0), Some(Up)), Down);
        assert_eq!(infer_goal_direction(99.0, Some(3.0), Some(Down)), Up);
        assert_eq!(infer_goal_direction(5.0, None, Some(Down)), Down);
        assert_eq!(infer_goal_direction(5.0, None, None), Up);
        assert_eq!(infer_goal_direction(5.0, Some(5.0), Some(Down)), Down);
        assert_eq!(infer_goal_direction(5.0, Some(5.0), None), Up);
    }

    fn project_input() -> ListSettingsInput {
        ListSettingsInput {
            settings_for: SettingsFor::Project,
            ..editor_input()
        }
    }

    /// Every tab, section and row drawn, by path, in order.
    fn drawn(layout: &ListSettingsLayout) -> Vec<(String, Option<SettingsRow>)> {
        let mut found = Vec::new();
        for tab in &layout.tabs {
            found.push((tab.id.to_string(), None));
            for section in &tab.sections {
                found.push((format!("{}/{}", tab.id, section.id), None));
                for row in &section.rows {
                    let path = format!("{}/{}/{}", tab.id, section.id, row.id);
                    found.push((path, Some(row.clone())));
                }
            }
        }
        found
    }

    /// ADEV-1686: whoever reads them, a list in a project and that project draw the same settings in
    /// the same order, but for the entries that carry a reason. Compared from the answers, so a gate
    /// that quietly reads `settings_for` fails here too.
    #[test]
    fn adev_1686_a_list_and_a_project_differ_only_with_a_reason() {
        let reasons = one_sided();
        let excused = |path: &str, side: SettingsFor| {
            reasons.iter().any(|entry| {
                entry.only_for == side
                    && (path == entry.path || path.starts_with(&format!("{}/", entry.path)))
            })
        };
        for bits in 0..8u8 {
            let list = ListSettingsInput {
                settings_for: SettingsFor::List,
                list_kind: ListKind::Regular,
                in_project: true,
                has_board: bits & 1 != 0,
                can_edit_settings: bits & 2 != 0,
                filters_as_tab: bits & 4 != 0,
            };
            let for_list = drawn(&layout(list));
            let for_project = drawn(&layout(ListSettingsInput {
                settings_for: SettingsFor::Project,
                ..list
            }));
            let both = |mine: &[(String, Option<SettingsRow>)], side| {
                mine.iter()
                    .filter(|(path, _)| !excused(path, side))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                both(&for_list, SettingsFor::List),
                both(&for_project, SettingsFor::Project),
                "{list:?}"
            );
        }
        for bits in 0..4u8 {
            let list = SettingsPartsInput {
                settings_for: SettingsFor::List,
                list_kind: ListKind::Regular,
                can_edit_settings: bits & 1 != 0,
                can_edit_tasks: bits & 2 != 0,
            };
            let project = SettingsPartsInput {
                settings_for: SettingsFor::Project,
                ..list
            };
            let both = |input: SettingsPartsInput| {
                parts(input)
                    .into_iter()
                    .filter(|part| {
                        !excused(&format!("{}:{}", part.section, part.id), input.settings_for)
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(both(list), both(project), "{list:?}");
        }
    }

    /// ADEV-1686: a reason says something, and every path is one of a kind.
    #[test]
    fn adev_1686_every_difference_says_why() {
        let found = one_sided();
        for entry in &found {
            assert!(entry.reason.len() > 20, "{} says no reason", entry.path);
        }
        let paths: std::collections::BTreeSet<_> = found.iter().map(|e| &e.path).collect();
        assert_eq!(paths.len(), found.len());
    }

    /// ADEV-1686: a section drawn for somebody always has something in it.
    #[test]
    fn adev_1686_no_section_is_drawn_empty() {
        for input in every_input() {
            for tab in layout(input).tabs {
                assert!(!tab.sections.is_empty(), "{} {input:?}", tab.id);
                for section in tab.sections {
                    assert!(!section.rows.is_empty(), "{} {input:?}", section.id);
                }
            }
        }
    }

    /// ADEV-1686: a project's Project & Agents tab is the list's, without which project the list is
    /// in and board on or off. It needs no `inProject`, and is never a saved filter.
    #[test]
    fn adev_1686_a_project_has_the_agents_tab() {
        let built = layout(ListSettingsInput {
            in_project: false,
            list_kind: ListKind::SavedFilter,
            ..project_input()
        });
        assert_eq!(built, layout(project_input()));
        assert_eq!(tab_ids(&built), vec!["members", "admin", "projectAgents"]);
        assert_eq!(
            section_ids(&built, "projectAgents"),
            section_ids(&layout(editor_input()), "projectAgents")
        );
        let project = &built.tabs[2].sections[0];
        assert_eq!(
            project.rows.iter().map(|row| row.id).collect::<Vec<_>>(),
            vec!["projectKey"]
        );
        assert_eq!(
            section_ids(&built, "admin"),
            vec![
                "nameAndDescription",
                "appearance",
                "projectLists",
                "dangerZone"
            ]
        );
    }

    /// ADEV-1686: people, shared agents and your own agents, for a list and for a project. Somebody
    /// who may not edit the settings still brings their own.
    #[test]
    fn adev_1686_members_holds_agents_for_both() {
        let ids = |settings_for, can_edit_settings| {
            parts(SettingsPartsInput {
                settings_for,
                list_kind: ListKind::Regular,
                can_edit_settings,
                can_edit_tasks: true,
            })
            .iter()
            .map(|part| part.id)
            .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(SettingsFor::Project, true),
            vec!["people", "sharedAgents", "ownAgents", "agentsAlive"]
        );
        assert_eq!(
            ids(SettingsFor::List, true),
            vec![
                "people",
                "sharedAgents",
                "ownAgents",
                "privacy",
                "agentsAlive"
            ]
        );
        for side in [SettingsFor::List, SettingsFor::Project] {
            assert_eq!(ids(side, false), vec!["people", "ownAgents"]);
        }
    }

    /// ADEV-1686: a part is drawn in a section the layout has.
    #[test]
    fn adev_1686_every_part_names_a_section() {
        for input in [editor_input(), project_input()] {
            let sections: Vec<&str> = layout(input)
                .tabs
                .iter()
                .flat_map(|tab| tab.sections.iter().map(|section| section.id))
                .collect();
            assert!(PARTS.iter().all(|e| sections.contains(&e.part.section)));
        }
    }

    fn editor_input() -> ListSettingsInput {
        ListSettingsInput {
            settings_for: SettingsFor::List,
            list_kind: ListKind::Regular,
            in_project: true,
            has_board: true,
            can_edit_settings: true,
            filters_as_tab: true,
        }
    }

    fn tab_ids(layout: &ListSettingsLayout) -> Vec<&str> {
        layout.tabs.iter().map(|tab| tab.id).collect()
    }

    fn section_ids<'a>(layout: &'a ListSettingsLayout, tab: &str) -> Vec<&'a str> {
        layout
            .tabs
            .iter()
            .find(|candidate| candidate.id == tab)
            .map(|tab| tab.sections.iter().map(|section| section.id).collect())
            .unwrap_or_default()
    }

    /// ADEV-528: iOS's order, with Project & Agents last.
    #[test]
    fn adev_528_tabs_are_in_ios_order_with_project_and_agents_last() {
        assert_eq!(
            tab_ids(&layout(editor_input())),
            vec!["filters", "members", "insights", "admin", "projectAgents"]
        );
    }

    /// ADEV-528: web keeps Filters in its toolbar, so asking for no tab drops only that tab.
    #[test]
    fn adev_528_filters_is_a_tab_only_where_the_platform_asks() {
        let web = layout(ListSettingsInput {
            filters_as_tab: false,
            ..editor_input()
        });
        assert_eq!(
            tab_ids(&web),
            vec!["members", "insights", "admin", "projectAgents"]
        );
    }

    /// ADEV-528: a reader who cannot edit sees Members and Insights only.
    #[test]
    fn adev_528_admin_and_project_tabs_are_for_editors_only() {
        let reader = layout(ListSettingsInput {
            can_edit_settings: false,
            ..editor_input()
        });
        assert_eq!(tab_ids(&reader), vec!["filters", "members", "insights"]);
    }

    /// ADEV-528: a saved filter has no Insights, no External sync and no project.
    #[test]
    fn adev_528_a_saved_filter_drops_insights_sync_and_project() {
        let filter = layout(ListSettingsInput {
            list_kind: ListKind::SavedFilter,
            ..editor_input()
        });
        assert_eq!(tab_ids(&filter), vec!["filters", "members", "admin"]);
        assert!(!section_ids(&filter, "admin").contains(&"externalSync"));
    }

    /// ADEV-528: Admin's sections, in order, with the description moved in from web's Agents tab.
    #[test]
    fn adev_528_admin_sections_are_in_order() {
        let built = layout(editor_input());
        assert_eq!(
            section_ids(&built, "admin"),
            vec![
                "nameAndDescription",
                "appearance",
                "defaultTaskSettings",
                "externalSync",
                "recentlyCompleted",
                "listId",
                "dangerZone"
            ]
        );
        let name = &built.tabs[3].sections[0];
        assert_eq!(
            name.rows.iter().map(|row| row.id).collect::<Vec<_>>(),
            vec!["name", "description"]
        );
    }

    /// ADEV-528: board columns and board rows are edited here, and only when there is a board.
    #[test]
    fn adev_528_board_columns_and_rows_need_a_board() {
        let built = layout(editor_input());
        assert_eq!(
            section_ids(&built, "projectAgents"),
            vec![
                "project",
                "boardColumns",
                "boardRows",
                "goals",
                "connectedServices",
                "ideas",
                "aiAgent",
                "agentPolicy"
            ]
        );
        let columns = &built.tabs[4].sections[1].rows[0];
        assert_eq!(
            columns.operations,
            vec!["add", "rename", "reorder", "remove"]
        );
        let rows = &built.tabs[4].sections[2].rows[0];
        assert_eq!(rows.operations, vec!["add", "reorder", "remove"]);

        let no_board = layout(ListSettingsInput {
            has_board: false,
            ..editor_input()
        });
        let ids = section_ids(&no_board, "projectAgents");
        assert!(!ids.contains(&"boardColumns") && !ids.contains(&"boardRows"));
    }

    /// ADEV-528 and ADEV-476: in no project the Project section offers to create one, and the
    /// sections that read a project are left out. Goals stay, since saving one makes the project.
    #[test]
    fn adev_528_no_project_offers_to_create_one() {
        let built = layout(ListSettingsInput {
            in_project: false,
            has_board: true,
            ..editor_input()
        });
        assert_eq!(
            section_ids(&built, "projectAgents"),
            vec!["project", "goals", "aiAgent", "agentPolicy"]
        );
        let project = &built.tabs[4].sections[0];
        assert_eq!(
            project.rows.iter().map(|row| row.id).collect::<Vec<_>>(),
            vec!["createProject"]
        );
    }

    /// ADEV-528: a goal's metric source comes before which way is better, the target, its date and
    /// the current value; a guardrail has its statement, Stated or Enforced, and its limit.
    #[test]
    fn adev_528_goals_and_guardrails_carry_their_fields_in_order() {
        let built = layout(editor_input());
        let goals = &built.tabs[4].sections[3];
        assert_eq!(goals.rows[0].fields, GOAL_FIELDS.to_vec());
        assert_eq!(goals.rows[1].fields, GUARDRAIL_FIELDS.to_vec());
    }

    /// Every label is a catalog key under `list_settings.`, so no client writes the words.
    #[test]
    fn adev_528_every_label_is_a_list_settings_key() {
        let keys = keys();
        assert!(keys.iter().all(|key| key.starts_with("list_settings.")));
        assert!(keys.contains(&"list_settings.tab.project_agents"));
        assert!(
            !keys.contains(&""),
            "no empty key leaks out of an untitled row"
        );
    }

    /// ADEV-591: the words of "How ideas are judged" and a custom connector are core keys, so no
    /// client writes them by hand.
    #[test]
    fn adev_591_ideas_and_services_words_are_core_keys() {
        let keys = keys();
        for key in IDEAS_KEYS.iter().chain(SERVICES_KEYS.iter()) {
            assert!(keys.contains(key), "{key} is not a core key");
        }
    }

    /// ADEV-593: the words of the agent policy editor are core keys, so no client writes them by
    /// hand, and the nine actions are the nine autonomy fields.
    #[test]
    fn adev_593_agent_policy_words_are_core_keys() {
        let keys = keys();
        for key in AGENT_POLICY_KEYS
            .iter()
            .chain(AGENT_POLICY_ACTIONS.iter().map(|(_, key)| key))
        {
            assert!(keys.contains(key), "{key} is not a core key");
        }
        assert_eq!(AGENT_POLICY_ACTIONS.len(), 9);
    }

    /// ADEV-475 as data: the built-in estimator is never offered, a custom endpoint only on `true`,
    /// and anything missing offers nothing.
    #[test]
    fn adev_528_source_offering_follows_web() {
        let signals: GoalSignals = serde_json::from_value(serde_json::json!({
            "metricSources": [{ "key": "posthog", "name": "PostHog" }],
            "estimators": [{ "key": "builtin", "name": "Built in" }, { "key": "linear", "name": "Linear" }],
            "customEndpoints": true,
        }))
        .expect("decodes");
        let offering = source_offering(&signals);
        assert_eq!(offering.metric.len(), 1);
        assert!(offering.experiment.is_empty());
        assert_eq!(
            offering
                .estimator
                .iter()
                .map(|s| s.key.as_str())
                .collect::<Vec<_>>(),
            vec!["linear"]
        );
        assert!(offering.custom_endpoints);
        assert_eq!(
            source_offering(&GoalSignals::default()),
            SourcesOffering::default()
        );
    }

    #[test]
    fn adev_528_a_custom_endpoint_asks_for_its_url_and_may_take_a_secret() {
        let custom = connect_fields(CUSTOM_SERVICE);
        assert_eq!(custom.required, vec!["endpointUrl"]);
        assert_eq!(custom.optional, vec!["credential"]);
        assert!(connect_fields("posthog").required.is_empty());
    }
}
