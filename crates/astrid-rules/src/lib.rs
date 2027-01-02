//! Astrid's pure rules — the half of the shared core that waits on nothing.
//!
//! Models in their wire shape, and every rule that must read identically on web, Apple and
//! Windows: repeating rollover, permissions, filters, search and smart parsing, the keyboard
//! scheme, board columns and the Waiting lane, the editing session, markdown, and the rows a screen draws from. Plus
//! [`rules::run_json`], the synchronous JSON-in/JSON-out door to them.
//!
//! **No I/O, by construction.** Nothing here reads a clock, a disk, the network or the OS's
//! entropy: "now", the person's zone and anything else a rule depends on arrives as an argument.
//! That is what lets this crate build for `wasm32-unknown-unknown`, so the web can run the same
//! rules the apps do (CI builds it for that target). The cache, the Outbox, the API client and
//! sync live in `astrid-core`, which depends on this crate and re-exports every module here at
//! its old path (`astrid_core::repeating`, `astrid_core::rules`, …).

pub mod agent_connections;
pub mod agent_name;
pub mod agent_protocol;
pub mod astrid_reply;
pub mod attention;
pub mod board;
pub mod board_cards;
pub mod board_rows;
pub mod board_status;
pub mod brand_colors;
pub mod capabilities;
pub mod comment_attach_menu;
pub mod comment_permissions;
pub mod composer;
pub mod copy;
pub mod decision_grid;
pub mod decisions;
pub mod editing;
pub mod empathy;
pub mod empty_art;
pub mod empty_state;
pub mod envelope;
pub mod filters;
pub mod identifier;
pub mod keyboard;
pub mod list_defaults;
pub mod list_opening;
pub mod list_project_moves;
pub mod live_updates;
pub mod manual_order;
#[cfg(feature = "markdown")]
pub mod markdown;
pub mod model;
#[cfg(feature = "orchestration")]
pub mod orchestration;
pub mod palette;
pub mod parse;
pub mod permissions;
pub mod personal_agents;
pub mod plurals;
pub mod project_people;
pub mod project_view;
pub mod questions;
pub mod reminders;
pub mod repeating;
pub mod reply_hand_back;
pub mod results;
pub mod row_swipe;
pub mod rows;
pub mod rules;
pub mod selection;
pub mod smart_tasks;
pub mod surface_header;
pub mod theme;
pub mod title_display;
#[cfg(feature = "orchestration")]
pub mod tradeoff;
pub mod waiting;
pub mod working;
