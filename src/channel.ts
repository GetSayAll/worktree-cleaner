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
 * `mas` is the Mac App Store build. `microsoft-store` is the EXE/MSI build
 * submitted to Microsoft Store; that Store does not update EXE/MSI apps, so the
 * build still checks the project's GitHub release feed.
 */
export const DISTRIBUTION_CHANNEL: DistributionChannel =
  channel === "mas" || channel === "microsoft-store" ? channel : "direct";

/**
 * Whether the store that installed this build owns its updates.
 *
 * Only the Mac App Store build is managed today. A future MSIX build would join
 * it; the current Microsoft Store route is EXE/MSI and keeps the GitHub feed.
 */
export function updatesAreManaged(): boolean {
  return DISTRIBUTION_CHANNEL === "mas";
}
