import { createApp } from "vue";
import App from "./App.vue";
import { updatesAreManaged } from "./channel";
import { setHomeDirectory } from "./format";
import { homeDir, hostOs, isDesktop, systemAccent } from "./platform";
import { checkForUpdates } from "./update";
import "./styles.css";

// Which host is drawing the window. The stylesheet needs it for one thing: on
// macOS the window has no title bar (see `titleBarStyle` in tauri.conf.json), so
// the traffic lights float over the top-left corner and the sidebar has to leave
// them a strip to sit in. A browser preview has no lights, which is why the flag is
// only set when there is a desktop shell.
const desktop = isDesktop();
if (desktop) document.documentElement.dataset.host = hostOs();

// The whitelist editor accepts `~`; the core expands it. Give the UI the same
// meaning once the desktop shell answers, so a blocked VM is visible as blocked
// instead of being discovered only by the executor.
void homeDir().then(setHomeDirectory);

createApp(App).mount("#app");

/**
 * The accent the operating system is using, applied once the host answers.
 *
 * After the first paint rather than before it: the window is already on screen when
 * this module runs, so waiting for a round trip to the host would buy a correct
 * accent with a longer blank window. What the correction actually changes is the
 * selected nav row and the primary button, so it reads as a tint settling.
 *
 * Set inline on the root element rather than by swapping a stylesheet: an inline
 * declaration is the one thing that outranks `:root[data-theme="dark"]` without a
 * specificity duel, and the shades the stylesheet derives from `--accent` follow it.
 */
void systemAccent().then((accent) => {
  if (accent) document.documentElement.style.setProperty("--accent", accent);
});

/**
 * The update check, a few seconds after the window is up.
 *
 * Not before: the app is usable while this waits, and the window that the user
 * is looking at should not wait for the network. Not on every page change
 * either: one check per launch is enough, and the Settings page has a button for
 * the times when a check right now is what is wanted.
 *
 * A failure is quiet. A build that cannot reach the release feed is a build that
 * still works, and a banner about it on every launch would be noise.
 */
if (desktop && !updatesAreManaged()) {
  window.setTimeout(() => {
    void checkForUpdates();
  }, 3000);
}
