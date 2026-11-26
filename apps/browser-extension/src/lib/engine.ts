/**
 * Lazy, idempotent loader for the Rust/WASM core. All synchronization logic
 * lives in Rust (ADR-0008); this module only initializes it.
 */
import init, { LyricsEngine, lrcLineCount } from '@lyrust/wasm';
import wasmUrl from '@lyrust/wasm/lyrust_wasm_bg.wasm?url';

let ready: Promise<void> | null = null;

export function loadCore(): Promise<void> {
  ready ??= init({ module_or_path: wasmUrl }).then(() => undefined);
  return ready;
}

/** Splits a core error (`"CODE: description"`) into its parts. */
export function coreError(error: unknown): { code: string; message: string } {
  const text = error instanceof Error ? error.message : String(error);
  const match = /^([A-Z0-9_]+): (.*)$/s.exec(text);
  return match !== null && match[1] !== undefined && match[2] !== undefined
    ? { code: match[1], message: match[2] }
    : { code: 'CORE_ERROR', message: text };
}

export { LyricsEngine, lrcLineCount };
