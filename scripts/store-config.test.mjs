// The Store package is a different Windows build, not a flag on the release
// build. These checks keep the two properties certification depends on from
// drifting: a standalone installer and a silent, per-user uninstall.

import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const store = JSON.parse(
  readFileSync(new URL("../src-tauri/tauri.windows.store.conf.json", import.meta.url), "utf8")
);
const windows = JSON.parse(
  readFileSync(new URL("../src-tauri/tauri.windows.conf.json", import.meta.url), "utf8")
);

describe("the Microsoft Store build", () => {
  it("is a standalone installer", () => {
    expect(store.bundle.windows.webviewInstallMode).toMatchObject({
      type: "offlineInstaller",
      silent: true
    });
    expect(store.bundle.createUpdaterArtifacts).toBe(false);
  });

  it("installs for the current user without a language dialog", () => {
    expect(store.bundle.windows.nsis.installMode).toBe("currentUser");
    expect(store.bundle.windows.nsis.displayLanguageSelector).toBe(false);
  });

  it("keeps the silent-uninstall hook in both Windows builds", () => {
    expect(store.bundle.windows.nsis.installerHooks).toBe("./windows/uninstall-hooks.nsh");
    expect(windows.bundle.windows.nsis.installerHooks).toBe("./windows/uninstall-hooks.nsh");
  });
});
