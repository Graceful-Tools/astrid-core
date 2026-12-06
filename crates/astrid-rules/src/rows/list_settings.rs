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

/// Everything the layout depends on. The rules door takes it as is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSettingsInput {
    #[serde(default)]
    pub list_kind: ListKind,
    #[serde(default)]
    pub in_project: bool,
    /// Whether the list's project shows a board. Ignored when the list is in no project.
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

fn row(id: &'static str, kind: RowKind, title_key: &'static str) -> SettingsRow {
    SettingsRow {
        id,
        kind,
        title_key: Some(title_key),
        operations: Vec::new(),
        fields: Vec::new(),
    }
}

fn editor(id: &'static str, operations: &[&'static str], fields: &[&'static str]) -> SettingsRow {
    SettingsRow {
        id,
        kind: RowKind::Editor,
        title_key: None,
        operations: operations.to_vec(),
        fields: fields.to_vec(),
    }
}

fn section(id: &'static str, title_key: &'static str, rows: Vec<SettingsRow>) -> SettingsSection {
    SettingsSection {
        id,
        title_key: Some(title_key),
        rows,
    }
}

/// A tab that is a single editor, with no section title of its own.
fn single_editor_tab(id: &'static str, title_key: &'static str) -> SettingsTab {
    SettingsTab {
        id,
        title_key,
        sections: vec![SettingsSection {
            id,
            title_key: None,
            rows: vec![editor(id, &[], &[])],
        }],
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

fn admin_tab(input: &ListSettingsInput) -> SettingsTab {
    let mut sections = vec![
        section(
            "nameAndDescription",
            "list_settings.section.name_and_description",
            vec![
                row("name", RowKind::Text, "list_settings.row.name"),
                // Moved here from web's Agents tab, where it was "Agent instructions".
                row(
                    "description",
                    RowKind::MultilineText,
                    "list_settings.row.description",
                ),
            ],
        ),
        section(
            "appearance",
            "list_settings.section.appearance",
            vec![
                row("image", RowKind::Image, "list_settings.row.image"),
                row("color", RowKind::Color, "list_settings.row.color"),
            ],
        ),
        section(
            "defaultTaskSettings",
            "list_settings.section.default_task_settings",
            // The pickers themselves are `listDefaultPicks`.
            vec![editor("defaultTaskSettings", &[], &[])],
        ),
    ];
    if input.list_kind != ListKind::SavedFilter {
        sections.push(section(
            "externalSync",
            "list_settings.section.external_sync",
            vec![editor("externalSync", &[], &[])],
        ));
    }
    sections.extend([
        section(
            "recentlyCompleted",
            "list_settings.section.recently_completed",
            vec![SettingsRow {
                title_key: None,
                ..row("recentlyCompleted", RowKind::Picker, "")
            }],
        ),
        section(
            "listId",
            "list_settings.section.list_id",
            vec![SettingsRow {
                title_key: None,
                ..row("listId", RowKind::CopyValue, "")
            }],
        ),
        section(
            "dangerZone",
            "list_settings.section.danger_zone",
            vec![row(
                "deleteList",
                RowKind::DestructiveAction,
                "list_settings.row.delete_list",
            )],
        ),
    ]);
    SettingsTab {
        id: "admin",
        title_key: "list_settings.tab.admin",
        sections,
    }
}

fn project_tab(input: &ListSettingsInput) -> SettingsTab {
    let project_rows = if input.in_project {
        vec![
            row("project", RowKind::Picker, "list_settings.row.project"),
            row("board", RowKind::Toggle, "list_settings.row.board"),
            row("projectKey", RowKind::Text, "list_settings.row.project_key"),
        ]
    } else {
        vec![row(
            "createProject",
            RowKind::Action,
            "list_settings.row.create_project",
        )]
    };
    let mut sections = vec![section(
        "project",
        "list_settings.section.project",
        project_rows,
    )];
    if input.in_project && input.has_board {
        sections.push(section(
            "boardColumns",
            "list_settings.section.board_columns",
            vec![editor("boardColumns", &ORDERED, &[])],
        ));
        sections.push(section(
            "boardRows",
            "list_settings.section.board_rows",
            // A swimlane is a list, named elsewhere: there is nothing to rename here.
            vec![editor("boardRows", &["add", "reorder", "remove"], &[])],
        ));
    }
    sections.push(section(
        "goals",
        "list_settings.section.goals",
        vec![
            editor("goals", &["add", "remove"], &GOAL_FIELDS),
            editor("guardrails", &["add", "remove"], &GUARDRAIL_FIELDS),
        ],
    ));
    if input.in_project {
        sections.push(section(
            "connectedServices",
            "list_settings.section.connected_services",
            vec![editor(
                "connectedServices",
                &["connect", "test", "remove"],
                &[],
            )],
        ));
        sections.push(section(
            "ideas",
            "list_settings.section.ideas",
            vec![editor("ideas", &[], &[])],
        ));
    }
    sections.push(section(
        "aiAgent",
        "list_settings.section.ai_agent",
        vec![
            row("model", RowKind::Picker, "list_settings.row.model"),
            row(
                "repository",
                RowKind::Picker,
                "list_settings.row.repository",
            ),
        ],
    ));
    sections.push(section(
        "agentPolicy",
        "list_settings.section.agent_policy",
        vec![editor("agentPolicy", &[], &[])],
    ));
    SettingsTab {
        id: "projectAgents",
        title_key: "list_settings.tab.project_agents",
        sections,
    }
}

/// The tabs, sections and rows of a list's settings, in the order every client draws them.
pub fn layout(input: ListSettingsInput) -> ListSettingsLayout {
    let mut tabs = Vec::new();
    if input.filters_as_tab {
        tabs.push(single_editor_tab("filters", "list_settings.tab.filters"));
    }
    tabs.push(single_editor_tab("members", "list_settings.tab.members"));
    if input.list_kind != ListKind::SavedFilter {
        tabs.push(single_editor_tab("insights", "list_settings.tab.insights"));
    }
    if input.can_edit_settings {
        tabs.push(admin_tab(&input));
        if input.list_kind != ListKind::SavedFilter {
            tabs.push(project_tab(&input));
        }
    }
    ListSettingsLayout { tabs }
}

/// Every input the layout can be asked about, for anything that needs every key it can return.
pub fn every_input() -> Vec<ListSettingsInput> {
    let mut inputs = Vec::new();
    for list_kind in [ListKind::Regular, ListKind::SavedFilter, ListKind::Status] {
        for bits in 0..16u8 {
            inputs.push(ListSettingsInput {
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

    fn editor_input() -> ListSettingsInput {
        ListSettingsInput {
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
