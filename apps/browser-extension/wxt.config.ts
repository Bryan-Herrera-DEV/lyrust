import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'wxt';

/**
 * Permanent Firefox add-on ID. Never change it after the first AMO
 * submission: it identifies the add-on and derives the OAuth redirect URL.
 */
const GECKO_ID = '{24769e29-2d24-4a4c-90ad-e5a1d3ff1044}';

export default defineConfig({
  srcDir: 'src',
  modules: ['@wxt-dev/module-svelte'],
  manifestVersion: 3,
  vite: () => ({
    plugins: [tailwindcss()],
    build: { target: 'es2022' },
  }),
  zip: {
    name: 'lyrust',
    // AMO reviewers rebuild the extension, including the Rust→WASM core, from
    // this archive (docs/engineering/release.md). Paths are monorepo-relative.
    sourcesRoot: '../..',
    includeSources: [
      'apps/browser-extension/**',
      'packages/lyrust-wasm/package.json',
      'crates/**',
      'Cargo.toml',
      'Cargo.lock',
      'rust-toolchain.toml',
      'package.json',
      'pnpm-workspace.yaml',
      'pnpm-lock.yaml',
      'justfile',
      'tsconfig.base.json',
      'docs/engineering/release.md',
    ],
    excludeSources: ['**/target/**', 'packages/lyrust-wasm/pkg/**', 'apps/browser-extension/.output/**'],
  },
  manifest: ({ browser }) => ({
    name: 'Lyrust',
    description: 'Lyrics beyond the player: a synchronized, customizable lyrics window.',
    // Least privilege (docs/security/threat-model.md): no content scripts,
    // no host access beyond the two Spotify origins used by the background.
    permissions: ['storage', 'identity'],
    host_permissions: ['https://accounts.spotify.com/*', 'https://api.spotify.com/*'],
    content_security_policy: {
      extension_pages: "script-src 'self' 'wasm-unsafe-eval'; object-src 'self';",
    },
    action: { default_title: 'Lyrust' },
    ...(browser === 'firefox'
      ? {
          browser_specific_settings: {
            gecko: {
              id: GECKO_ID,
              strict_min_version: '140.0',
              data_collection_permissions: { required: ['none'] },
            },
            // Desktop is the supported target; this only states the minimum
            // Android version that understands `data_collection_permissions`.
            gecko_android: { strict_min_version: '142.0' },
          },
        }
      : {}),
  }),
});
