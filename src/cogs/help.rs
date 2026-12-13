//! ヘルプの入口（cogs/ 6ファイルの1つ）。
//!
//! 対応表（機能 → 実装モジュール → Cog）:
//!     help    core/help/help/cog.py   HelpCog
//!
//! The implementation lives in core.help.help.cog; this module only
//! re-exports its names so existing imports and patch targets on
//! cogs.help keep working."

pub use crate::core::help::help::cog::_category;
pub use crate::core::help::help::cog::_permission_note;
pub use crate::core::help::help::cog::category_pages;
pub use crate::core::help::help::cog::clip;
pub use crate::core::help::help::cog::command_choices;
pub use crate::core::help::help::cog::command_embed;
pub use crate::core::help::help::cog::discord_markdown;
pub use crate::core::help::help::cog::entry_line;
pub use crate::core::help::help::cog::guide_embed;
pub use crate::core::help::help::cog::overview_embed;
pub use crate::core::help::help::cog::panel_action_lines;
pub use crate::core::help::help::cog::setup;
pub use crate::core::help::help::cog::CategorySelect;
pub use crate::core::help::help::cog::CommandView;
pub use crate::core::help::help::cog::FunctionSelect;
pub use crate::core::help::help::cog::GuideSelect;
pub use crate::core::help::help::cog::HelpCog;
pub use crate::core::help::help::cog::CATEGORY_GUIDE;
pub use crate::core::help::help::cog::CHOICES;
pub use crate::core::help::help::cog::CHOICE_TEXT;
pub use crate::core::help::help::cog::COLOR;
pub use crate::core::help::help::cog::EMBED_DESCRIPTION;
pub use crate::core::help::help::cog::EMBED_TITLE;
pub use crate::core::help::help::cog::FIELD_NAME;
pub use crate::core::help::help::cog::FIELD_VALUE;
pub use crate::core::help::help::cog::MAX_FIELDS;
pub use crate::core::help::help::cog::OPTION_TEXT;
pub use crate::core::help::help::cog::PAGE_BUDGET;
pub use crate::core::help::help::cog::SELECT_OPTIONS;
pub use crate::core::help::help::cog::VIEW_TIMEOUT;
pub use crate::core::help::help::command_catalog::build_catalog;
pub use crate::core::help::help::command_catalog::command_key;
pub use crate::core::help::help::command_catalog::find_command;
pub use crate::core::help::help::command_catalog::permission_label;
pub use crate::core::help::help::command_catalog::registered_commands;
pub use crate::core::help::help::command_catalog::visible_commands;
pub use crate::core::support::emojis::BACK;
pub use crate::core::support::emojis::BOOK;
pub use crate::core::support::emojis::LEFT;
pub use crate::core::support::emojis::RIGHT;
pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.help.help.cog` has unresolved symbol(s): annotations, re, discord, app_commands, commands, edit_panel_v2, HelpView, BackView, CatalogHelpCommand (cogs/help.py:10:0)

fn main() {}
