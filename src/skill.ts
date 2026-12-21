// The agent skill is one file, read by agents and copied by the app.
//
// Imported with `?raw` so Vite bundles the same source the CLI embeds through
// `include_str!`; there is no second copy to drift.

import skillText from "../skills/worktree-cleaner/SKILL.md?raw";

export const AGENT_SKILL_TEXT = skillText;
