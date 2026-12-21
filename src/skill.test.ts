import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { AGENT_SKILL_TEXT } from "./skill";

// The skill is one source file: `wtc skill` embeds it with `include_str!` and the
// Settings page imports it with Vite's `?raw`, so a copy pasted into a second
// place would drift. This pins all three to the same document.
describe("the agent skill", () => {
  it("bundles the same SKILL.md the repository ships and the CLI embeds", () => {
    const skillPath = fileURLToPath(
      new URL("../skills/worktree-cleaner/SKILL.md", import.meta.url)
    );
    const fileText = readFileSync(skillPath, "utf8");
    expect(AGENT_SKILL_TEXT).toBe(fileText);

    const cliSource = readFileSync(
      fileURLToPath(new URL("../crates/worktree-cli/src/lib.rs", import.meta.url)),
      "utf8"
    );
    expect(cliSource).toContain('include_str!("../../../skills/worktree-cleaner/SKILL.md")');
  });

  it("names the commands an agent needs", () => {
    expect(AGENT_SKILL_TEXT).toContain("name: worktree-cleaner");
    expect(AGENT_SKILL_TEXT).toContain("wtc scan");
    expect(AGENT_SKILL_TEXT).toContain("wtc plan");
    expect(AGENT_SKILL_TEXT).toContain("wtc clean");
    expect(AGENT_SKILL_TEXT).toContain("--acknowledge");
  });
});
