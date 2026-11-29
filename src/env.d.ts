/// <reference types="vite/client" />

interface ImportMetaEnv {
  /**
   * The channel this bundle is built for. Set by `scripts/build-channel.mjs`;
   * absent means the direct GitHub build.
   */
  readonly VITE_APP_CHANNEL?: "direct" | "mas" | "microsoft-store";
}
