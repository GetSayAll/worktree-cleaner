// The distribution channel this build was made for.
//
// The source is one; the channel is a build-time input. Vite replaces
// `import.meta.env.VITE_APP_CHANNEL` with the value the build script set, so the
// branch below is decided when the bundle is built, not when the app runs. A
// missing or unknown value is the direct GitHub build, which is also what a
// developer build and the browser preview are.

export type DistributionChannel = "direct" | "mas" | "microsoft-store";

const channel = import.meta.env.VITE_APP_CHANNEL;

/**
 * Which distribution channel this build belongs to.
 *
 * `mas` is the Mac App Store build. `microsoft-store` is the MSIX build
 * submitted to Microsoft Store; the Store owns installation and updates, so the
 * build makes no release-feed request.
 */
export const DISTRIBUTION_CHANNEL: DistributionChannel =
  channel === "mas" || channel === "microsoft-store" ? channel : "direct";

/**
 * Whether the store that installed this build owns its updates.
 *
 * The Mac App Store and Microsoft Store MSIX builds are both managed. The
 * direct GitHub build is the only one that checks the project's release feed.
 */
export function updatesAreManaged(): boolean {
  return DISTRIBUTION_CHANNEL === "mas" || DISTRIBUTION_CHANNEL === "microsoft-store";
}
