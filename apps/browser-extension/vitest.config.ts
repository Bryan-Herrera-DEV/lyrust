import { defineConfig } from 'vitest/config';

// Unit tests cover pure modules (protocol, PKCE, Spotify parsing, settings).
// Browser lifecycle and end-to-end tests run against real browsers (backlog P3-7).
export default defineConfig({
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
  },
});
