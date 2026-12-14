//! クイックコマンドの入口（cogs/ 6ファイル化で独立の入口を持つ）。
//!
//! 対応表（機能 → 実装モジュール → Cog）:
//!     quick   core/general/quick/cog.py   QuickCog
//!
//! The implementation lives in core.general.quick.cog; this module only
//! re-exports its names so existing imports and patch targets on
//! cogs.quick keep working."

pub use crate::core::general::quick::cog::_convert_param_input;
pub use crate::core::general::quick::cog::_matches;
pub use crate::core::general::quick::cog::autocomplete_choices;
pub use crate::core::general::quick::cog::filter_palette_actions;
pub use crate::core::general::quick::cog::missing_required_params;
pub use crate::core::general::quick::cog::palette_actions;
pub use crate::core::general::quick::cog::setup;
pub use crate::core::general::quick::cog::QuickCog;
pub use crate::core::general::quick::cog::QuickError;
pub use crate::core::general::quick::cog::QuickParamModal;
pub use crate::core::general::quick::cog::QuickParamPromptView;
pub use crate::core::general::quick::cog::AUTOCOMPLETE_LIMIT;
// UNIMPLEMENTED: project import `core.general.quick.cog` has unresolved symbol(s): annotations, logging, Any, discord, app_commands, commands, _send_ephemeral, dispatch_action (cogs/quick.py:10:0)

fn main() {}
