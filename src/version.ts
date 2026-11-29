// The version this build was made from.
//
// Normal and direct builds use the one number in `package.json`. The Mac App
// Store build can pass `VITE_APP_VERSION` because its App Store marketing line
// may be ahead of the GitHub release line; the build injects that number into
// both the front end and the bundle (see `vite.config.ts` and
// `scripts/mas-build.sh`). A literal written into a message table would drift
// the moment a release was cut, and the drift would only show up as an update
// that never arrives.

declare const __APP_VERSION__: string;

/**
 * The version, or a marker that says the number is not known.
 *
 * The fallback is not a plausible version on purpose: a build that somehow lost
 * the injected value should say so rather than pretend to be `0.0.0`.
 */
export const APP_VERSION: string =
  typeof __APP_VERSION__ === "string" ? __APP_VERSION__ : "unknown";
