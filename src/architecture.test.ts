import { readdirSync, readFileSync } from "node:fs";
import { join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import {
  CACHE_SCHEMA_VERSION,
  CONTAINER_SCHEMA_VERSION,
  GENERATED_CACHE_SCHEMA_VERSION,
  SIMULATOR_SCHEMA_VERSION,
  SNAPSHOT_SCHEMA_VERSION,
  TOOL_DATA_SCHEMA_VERSION,
  VIRTUAL_MACHINE_SCHEMA_VERSION,
  WORKSPACE_SCHEMA_VERSION
} from "./types";
import { hygieneRuleKey } from "./format";
import { en } from "./i18n/en";
import { zhCN } from "./i18n/zh-CN";

// Rules that are about the shape of the source tree rather than the behaviour of
// one function. Both exist because a plausible future edit would break them
// silently: nothing in the type system or the test suite notices.

const srcDir = fileURLToPath(new URL("./", import.meta.url));

function listSourceFiles(dir: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) files.push(...listSourceFiles(full));
    else if (/\.(ts|vue)$/.test(entry.name)) files.push(full);
  }
  return files;
}

/**
 * `assess` re-derives a safety level from a reason list. The scanner owns that
 * rule (`from_reasons` in crates/worktree-core/src/reason.rs); a second
 * implementation in the front end would drift from it. The helper therefore
 * exists only to build the mock snapshot, and only tests may import it besides.
 */
const ASSESS_IMPORT = /import\s*\{[^}]*\bassess\b[^}]*\}\s*from\s*["'][^"']*types["']/;

/** The file's path below `src/`, with forward slashes on every platform. */
function sourceName(file: string): string {
  return file.slice(srcDir.length).split(sep).join("/");
}

function isAllowedToUseAssess(file: string): boolean {
  const name = sourceName(file);
  if (name === "types.ts") return true; // the definition itself
  if (name === "mock/snapshot.ts") return true; // the mock snapshot builder
  return name.endsWith(".test.ts");
}

describe("source tree rules", () => {
  it("keeps the safety-level derivation out of production code", () => {
    const offenders = listSourceFiles(srcDir)
      .filter((file) => !isAllowedToUseAssess(file))
      .filter((file) => ASSESS_IMPORT.test(readFileSync(file, "utf8")))
      .map(sourceName);
    expect(offenders).toEqual([]);
  });

  it("agrees with the Rust core on the workspace and cache schema versions", () => {
    const lib = readFileSync(
      fileURLToPath(new URL("../crates/worktree-core/src/lib.rs", import.meta.url)),
      "utf8"
    );
    const cache = readFileSync(
      fileURLToPath(new URL("../crates/worktree-core/src/cache.rs", import.meta.url)),
      "utf8"
    );
    const simulator = readFileSync(
      fileURLToPath(new URL("../crates/worktree-core/src/simulator.rs", import.meta.url)),
      "utf8"
    );
    const toolData = readFileSync(
      fileURLToPath(new URL("../crates/worktree-core/src/tool_data.rs", import.meta.url)),
      "utf8"
    );
    const container = readFileSync(
      fileURLToPath(new URL("../crates/worktree-core/src/container.rs", import.meta.url)),
      "utf8"
    );
    const virtualMachine = readFileSync(
      fileURLToPath(new URL("../crates/worktree-core/src/virtual_machine.rs", import.meta.url)),
      "utf8"
    );
    const workspaceVersion = lib.match(/pub const WORKSPACE_SCHEMA_VERSION: u32 = (\d+);/);
    const cacheVersion = cache.match(/pub const CACHE_SCHEMA_VERSION: u32 = (\d+);/);
    const generatedVersion = cache.match(/pub const GENERATED_CACHE_SCHEMA_VERSION: u32 = (\d+);/);
    const simulatorVersion = simulator.match(/pub const SIMULATOR_SCHEMA_VERSION: u32 = (\d+);/);
    const toolDataVersion = toolData.match(/pub const TOOL_DATA_SCHEMA_VERSION: u32 = (\d+);/);
    const containerVersion = container.match(/pub const CONTAINER_SCHEMA_VERSION: u32 = (\d+);/);
    const virtualMachineVersion = virtualMachine.match(/pub const VM_SCHEMA_VERSION: u32 = (\d+);/);
    expect(workspaceVersion, "WORKSPACE_SCHEMA_VERSION not found").not.toBeNull();
    expect(cacheVersion, "CACHE_SCHEMA_VERSION not found").not.toBeNull();
    expect(generatedVersion, "GENERATED_CACHE_SCHEMA_VERSION not found").not.toBeNull();
    expect(simulatorVersion, "SIMULATOR_SCHEMA_VERSION not found").not.toBeNull();
    expect(toolDataVersion, "TOOL_DATA_SCHEMA_VERSION not found").not.toBeNull();
    expect(containerVersion, "CONTAINER_SCHEMA_VERSION not found").not.toBeNull();
    expect(virtualMachineVersion, "VM_SCHEMA_VERSION not found").not.toBeNull();
    expect(Number(workspaceVersion?.[1])).toBe(WORKSPACE_SCHEMA_VERSION);
    expect(Number(cacheVersion?.[1])).toBe(CACHE_SCHEMA_VERSION);
    expect(Number(generatedVersion?.[1])).toBe(GENERATED_CACHE_SCHEMA_VERSION);
    expect(Number(simulatorVersion?.[1])).toBe(SIMULATOR_SCHEMA_VERSION);
    expect(Number(toolDataVersion?.[1])).toBe(TOOL_DATA_SCHEMA_VERSION);
    expect(Number(containerVersion?.[1])).toBe(CONTAINER_SCHEMA_VERSION);
    expect(Number(virtualMachineVersion?.[1])).toBe(VIRTUAL_MACHINE_SCHEMA_VERSION);
  });

  it("registers an execute command for every new cleanup surface", () => {
    // D34's boundary is not only a flag in `surface.rs`: every cleanup surface
    // must have its own registered command, while an inventory without a cleanup
    // path must not acquire one by accident. The handler list is the authority
    // Tauri actually uses.
    const host = readFileSync(
      fileURLToPath(new URL("../src-tauri/src/lib.rs", import.meta.url)),
      "utf8"
    );
    const handler = host.match(/tauri::generate_handler!\[([\s\S]*?)\]/);
    expect(handler, "the Tauri handler list was not found").not.toBeNull();
    const commands = handler![1].split(",").map((name) => name.trim());
    for (const command of [
      "scan_simulators",
      "execute_simulator_plan",
      "scan_tool_data",
      "execute_tool_data_plan",
      "scan_containers",
      "execute_container_plan",
      "scan_virtual_machines",
      "execute_virtual_machine_plan"
    ]) {
      expect(commands, `${command} is not registered`).toContain(command);
    }
  });

  it("agrees with the Rust core on the snapshot schema version", () => {
    // The constant is defined twice on purpose — Rust owns the format, and
    // TypeScript owns the browser preview's sample snapshot — and a consumer that
    // reads a version it does not understand must reject the snapshot rather than
    // guess (D20).
    const rust = readFileSync(
      fileURLToPath(new URL("../crates/worktree-core/src/lib.rs", import.meta.url)),
      "utf8"
    );
    const found = rust.match(/pub const SNAPSHOT_SCHEMA_VERSION: u32 = (\d+);/);
    expect(found, "SNAPSHOT_SCHEMA_VERSION not found in the Rust core").not.toBeNull();
    expect(Number(found?.[1])).toBe(SNAPSHOT_SCHEMA_VERSION);
  });
});

// The contract says `src/types.ts` matches the Rust structs field for field, and that
// a change on either side lands in the same commit (DEV_CONTRACT section 3). Nothing
// enforced it: the two could drift and only a runtime failure in the desktop shell
// would say so. The schema version above is the same mechanism applied to one number.
//
// A regex over Rust source is a weaker parse than the compiler — a field written in a
// shape the pattern does not recognise would be missed. That is the mechanism this
// file already uses, and its failure mode is a false pass rather than a false alarm,
// which is why the field counts are also checked against a floor.

const coreDir = fileURLToPath(new URL("../crates/worktree-core/src/", import.meta.url));

function rustFields(source: string, struct: string): string[] | null {
  const block = source.match(new RegExp(`pub struct ${struct}\\s*\\{([\\s\\S]*?)\\n\\}`));
  if (!block) return null;
  return [...block[1].matchAll(/^[ \t]*pub (\w+):/gm)].map((match) => match[1]);
}

function tsFields(source: string, interfaceName: string): string[] | null {
  const block = source.match(
    new RegExp(`export interface ${interfaceName}\\s*\\{([\\s\\S]*?)\\n\\}`)
  );
  if (!block) return null;
  return [...block[1].matchAll(/^ {2}(\w+)\??:/gm)].map((match) => match[1]);
}

describe("the Rust-to-TypeScript field contract", () => {
  const types = readFileSync(join(srcDir, "types.ts"), "utf8");
  const core = {
    "lib.rs": readFileSync(join(coreDir, "lib.rs"), "utf8"),
    "cleanup.rs": readFileSync(join(coreDir, "cleanup.rs"), "utf8"),
    "reason.rs": readFileSync(join(coreDir, "reason.rs"), "utf8"),
    "hygiene.rs": readFileSync(join(coreDir, "hygiene.rs"), "utf8"),
    "cache.rs": readFileSync(join(coreDir, "cache.rs"), "utf8"),
    "simulator.rs": readFileSync(join(coreDir, "simulator.rs"), "utf8"),
    "tool_data.rs": readFileSync(join(coreDir, "tool_data.rs"), "utf8"),
    "container.rs": readFileSync(join(coreDir, "container.rs"), "utf8"),
    "virtual_machine.rs": readFileSync(join(coreDir, "virtual_machine.rs"), "utf8")
  };

  const structs: Array<[string, keyof typeof core]> = [
    ["ProjectSnapshot", "lib.rs"],
    ["CloneRetirement", "lib.rs"],
    ["WorkspaceRepository", "lib.rs"],
    ["WorkspaceSnapshot", "lib.rs"],
    ["CacheSnapshot", "cache.rs"],
    ["GeneratedCacheSnapshot", "cache.rs"],
    ["SimulatorSnapshot", "simulator.rs"],
    ["SimulatorRecord", "simulator.rs"],
    ["SimulatorDeletion", "simulator.rs"],
    ["SimulatorPlan", "simulator.rs"],
    ["ToolDataSnapshot", "tool_data.rs"],
    ["ToolDataRecord", "tool_data.rs"],
    ["ToolDataDeletion", "tool_data.rs"],
    ["ToolDataPlan", "tool_data.rs"],
    ["ContainerSnapshot", "container.rs"],
    ["ContainerRow", "container.rs"],
    ["ContainerRecord", "container.rs"],
    ["ContainerDeletion", "container.rs"],
    ["ContainerPlan", "container.rs"],
    ["VirtualMachineSnapshot", "virtual_machine.rs"],
    ["VirtualMachineRecord", "virtual_machine.rs"],
    ["VirtualMachineDeletion", "virtual_machine.rs"],
    ["VirtualMachinePlan", "virtual_machine.rs"],
    ["WorktreeRecord", "lib.rs"],
    ["ArtifactRecord", "lib.rs"],
    ["CleanupPlan", "lib.rs"],
    ["ResultEntry", "lib.rs"],
    ["HistoryEntry", "lib.rs"],
    ["ScanOptions", "lib.rs"],
    ["ExecutionOutcome", "cleanup.rs"],
    ["Reason", "reason.rs"],
    ["SafetyAssessment", "reason.rs"],
    ["ActivityEvent", "lib.rs"],
    ["HygieneFinding", "hygiene.rs"],
    ["HygieneRuleStatus", "hygiene.rs"],
    ["HygieneReport", "hygiene.rs"]
  ];

  for (const [name, file] of structs) {
    it(`keeps ${name} field for field`, () => {
      const rust = rustFields(core[file], name);
      const ts = tsFields(types, name);
      expect(rust, `${name} not found in ${file}`).not.toBeNull();
      expect(ts, `${name} not found in src/types.ts`).not.toBeNull();
      // A pattern that stopped matching would otherwise compare two empty lists and
      // pass; every contract struct has at least two fields.
      expect(rust!.length, `${name} parsed as empty`).toBeGreaterThan(1);
      expect(ts!.length, `${name} parsed as empty`).toBeGreaterThan(1);
      expect([...ts!].sort()).toEqual([...rust!].sort());
    });
  }

  it("keeps the reason-code list in step", () => {
    // Rust writes each code twice — once in `ALL`, once in `as_str` — and the string
    // form is the one the front end sees, so it is the one to compare.
    const rustCodes = [...core["reason.rs"].matchAll(/=> "((?:wt|af|cl|sim|dk)\.[a-z_]+)"/g)].map(
      (match) => match[1]
    );
    const block = types.match(/export type ReasonCode =([\s\S]*?);/);
    expect(block, "ReasonCode not found in src/types.ts").not.toBeNull();
    const tsCodes = [...block![1].matchAll(/"([a-z_]+\.[a-z_]+)"/g)].map((match) => match[1]);

    expect(rustCodes.length).toBeGreaterThan(20);
    expect([...tsCodes].sort()).toEqual([...rustCodes].sort());
  });

  it("gives every reason code a message in every locale", () => {
    // A code with no entry falls back to the core's English sentence, and the
    // fallback is silent — nothing fails, the reader just gets English on a
    // Chinese screen. So the check is on the table's keys, in both locales.
    const rustCodes = [...core["reason.rs"].matchAll(/=> "((?:wt|af|cl|sim|dk)\.[a-z_]+)"/g)].map(
      (match) => match[1]
    );
    const tableCodes = (table: typeof en): string[] =>
      Object.entries(table.reasons).flatMap(([family, entries]) =>
        Object.keys(entries).map((name) => `${family}.${name}`)
      );

    expect(tableCodes(en).sort()).toEqual([...rustCodes].sort());
    expect(tableCodes(zhCN).sort()).toEqual([...rustCodes].sort());
  });

  it("keeps the detail-code list, its type and its copy in step", () => {
    // Three places have to agree, or the result page shows something that means
    // nothing: the `#[serde(rename)]` the core sends, the union `src/types.ts`
    // types it as, and the key `detail.codes` looks it up by. A fourth place is
    // the field names `detail.fields` knows, which the `changed` codes quote.
    const lib = readFileSync(join(coreDir, "lib.rs"), "utf8");
    const rustCodes = [
      ...lib.matchAll(/#\[serde\(rename = "((?:worktree|artifact|prunable|precondition|bundled|clone|simulator|tool_data|virtual_machine|docker)[a-z_.]*)"\)\]/g)
    ].map((match) => match[1]);

    const block = types.match(/export type DetailCode =([\s\S]*?);/);
    expect(block, "DetailCode not found in src/types.ts").not.toBeNull();
    const tsCodes = [...block![1].matchAll(/"([a-z_.]+)"/g)].map((match) => match[1]);

    expect(rustCodes.length).toBeGreaterThan(10);
    const tableCodes = (table: typeof en): string[] =>
      Object.entries(table.detail.codes).flatMap(([family, entries]) =>
        Object.keys(entries).map((name) => `${family}.${name}`)
      );

    expect([...tsCodes].sort()).toEqual([...rustCodes].sort());
    expect(tableCodes(en).sort()).toEqual([...rustCodes].sort());
    expect(tableCodes(zhCN).sort()).toEqual([...rustCodes].sort());

    // Every field name the core can send has to be one the sentence can say.
    const fields = ["level", "prunable", "dirty", "untracked", "merged", "size", "files", "tracked", "ignored", "symlink"];
    expect(Object.keys(en.detail.fields).sort()).toEqual([...fields].sort());
    expect(Object.keys(zhCN.detail.fields).sort()).toEqual([...fields].sort());
  });

  it("keeps the activity-action list, its type and its copy in step", () => {
    // The same three places as the detail codes: what the core sends, what the
    // front end types it as, and what the copy table is read by.
    const lib = readFileSync(join(coreDir, "lib.rs"), "utf8");
    const rustActions = [
      ...lib.matchAll(/#\[serde\(rename = "((?:scan|workspace|project|plan|settings|cleanup|trash)\.[a-z]+)"\)\]/g)
    ].map((match) => match[1]);

    const block = types.match(/export type ActivityAction =([\s\S]*?);/);
    expect(block, "ActivityAction not found in src/types.ts").not.toBeNull();
    const tsActions = [...block![1].matchAll(/"([a-z]+\.[a-z]+)"/g)].map((match) => match[1]);

    const tableCodes = (table: typeof en): string[] =>
      Object.entries(table.activity.codes).flatMap(([family, entries]) =>
        Object.keys(entries).map((name) => `${family}.${name}`)
      );

    expect(rustActions.length).toBeGreaterThan(5);
    expect([...tsActions].sort()).toEqual([...rustActions].sort());
    expect(tableCodes(en).sort()).toEqual([...rustActions].sort());
    expect(tableCodes(zhCN).sort()).toEqual([...rustActions].sort());
  });

  it("keeps the hygiene rule list, its type and its copy in step", () => {
    // Three places, as above: the identifier the core sends, the union the front
    // end types it as, and the two tables that give it a title and a fix.
    const rustRules = [...core["hygiene.rs"].matchAll(/=> "([A-Z][0-9.]*)"/g)].map(
      (match) => match[1]
    );

    const block = types.match(/export type HygieneRule =([\s\S]*?);/);
    expect(block, "HygieneRule not found in src/types.ts").not.toBeNull();
    const tsRules = [...block![1].matchAll(/"([A-Z][0-9.]*)"/g)].map((match) => match[1]);

    expect(rustRules.length).toBeGreaterThan(20);
    expect([...tsRules].sort()).toEqual([...rustRules].sort());
    for (const table of [en, zhCN]) {
      // `B1.1` reaches the UI with its dot; the table spells it `B11` because a
      // key may not carry one (see `hygieneRuleKey`).
      expect(Object.keys(table.hygiene.rules).sort()).toEqual(rustRules.map(hygieneRuleKey).sort());
      expect(Object.keys(table.hygiene.fixes).sort()).toEqual(rustRules.map(hygieneRuleKey).sort());
    }
  });

  it("gives every hygiene situation a sentence under the rule that raises it", () => {
    // A finding with no entry falls back to its evidence line: true, but it leaves
    // the reader without the one thing the table is for. The states sit under the
    // rule they belong to, so the two have to agree twice over — the rule has to
    // exist and the situation has to be filed under it.
    const source = core["hygiene.rs"];

    // Three findings choose their situation in a `let` before they are built, so
    // a scan of `.state("…")` alone would miss them; those definitions are read
    // too, and attributed to the finding that follows them.
    const assigned = [...source.matchAll(/let state = [^;]*;/g)].map((match) => ({
      at: match.index ?? 0,
      states: [...match[0].matchAll(/"([a-z0-9_]+)"/g)].map((inner) => inner[1])
    }));

    const rustPairs: string[] = [];
    for (const call of source.matchAll(/HygieneFinding::new\(\s*HygieneRule::([A-Z][0-9.]*)/g)) {
      const rule = hygieneRuleKey(call[1]);
      const from = (call.index ?? 0) + call[0].length;
      const stateCall = /\.state\(([^)]*)\)/.exec(source.slice(from, from + 900));
      if (!stateCall) continue;
      const argument = stateCall[1].trim();
      if (argument.startsWith('"')) {
        rustPairs.push(`${rule}.${argument.replace(/"/g, "")}`);
        continue;
      }
      const at = from + stateCall.index;
      const definition = assigned.filter((entry) => entry.at < at).pop();
      for (const situation of definition?.states ?? []) rustPairs.push(`${rule}.${situation}`);
    }
    // The unobservable rules are built from a table rather than one call each, so
    // their pairing is read from that table.
    const unobservable = /const NOT_CHECKABLE[\s\S]*?\n\];/.exec(source)?.[0] ?? "";
    for (const rule of unobservable.matchAll(/HygieneRule::([A-Z][0-9.]*)/g)) {
      rustPairs.push(`${hygieneRuleKey(rule[1])}.not_checkable`);
    }

    const rustStates = [
      ...new Set([
        ...[...source.matchAll(/\.state\("([a-z0-9_]+)"\)/g)].map((match) => match[1]),
        ...assigned.flatMap((entry) => entry.states)
      ])
    ];
    const pairs = (table: typeof en): string[] =>
      Object.entries(table.hygiene.states).flatMap(([rule, entries]) =>
        Object.keys(entries).map((situation) => `${rule}.${situation}`)
      );

    expect(rustPairs.length).toBeGreaterThan(30);
    expect(rustStates.length).toBeGreaterThan(30);
    for (const table of [en, zhCN]) {
      // The core's sentence is the one that must exist. A situation filed under
      // the wrong rule — the plausible mistake, since the names are shared across
      // families — shows up here and nowhere else.
      const missing = rustPairs.filter((pair) => !pairs(table).includes(pair));
      expect(missing.sort()).toEqual([]);
      expect([...new Set(pairs(table).map((pair) => pair.slice(pair.indexOf(".") + 1)))]
        .sort())
        .toEqual([...rustStates].sort());
    }

    // Every rule key is one this build knows: a typo would otherwise leave a
    // situation with two sentences and its real one with none, and the pair
    // comparison above could not tell.
    const block = types.match(/export type HygieneRule =([\s\S]*?);/);
    const rules = [...(block?.[1] ?? "").matchAll(/"([A-Z][0-9.]*)"/g)].map((match) =>
      hygieneRuleKey(match[1])
    );
    expect(rules.length).toBeGreaterThan(20);
    for (const table of [en, zhCN]) {
      for (const rule of Object.keys(table.hygiene.states)) {
        expect(rules.includes(rule), `${rule} is not a known rule id`).toBe(true);
      }
    }
  });

  it("keeps the CLI plan thresholds in step with the desktop plan", () => {
    // The CLI builds a plan without the UI, so its high-risk thresholds and the
    // default artifact size live in Rust as well. They are the same D13 rules;
    // drifting one side would make the same selection need confirmation in only
    // one place.
    const plan = readFileSync(
      fileURLToPath(new URL("../crates/worktree-cli/src/plan.rs", import.meta.url)),
      "utf8"
    );
    const state = readFileSync(join(srcDir, "state.ts"), "utf8");
    const count = /ACK_COUNT_THRESHOLD[^=]*= (\d+)/;
    const size = /ACK_SIZE_THRESHOLD_BYTES[^=]*= (\d+) \* 1024 \* 1024 \* 1024/;
    expect(plan.match(count)?.[1]).toBe(state.match(count)?.[1]);
    expect(plan.match(size)?.[1]).toBe(state.match(size)?.[1]);
    expect(plan.match(size)?.[1]).toBe("10");

    const cli = readFileSync(
      fileURLToPath(new URL("../crates/worktree-cli/src/cli.rs", import.meta.url)),
      "utf8"
    );
    expect(cli).toMatch(/default_value_t = 10, value_name = "MB"/);
    expect(state).toMatch(/min_artifact_mb: 10,/);
  });
});
