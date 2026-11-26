import type { Appearance } from '../settings';

export const FONT_STACKS: Record<Appearance['fontFamily'], string> = {
  sans: 'var(--font-sans)',
  serif: 'var(--font-serif)',
  mono: 'var(--font-mono)',
};

/** Whether animations should be reduced, honoring the user setting first. */
export function prefersReducedMotion(motion: Appearance['motion']): boolean {
  if (motion === 'reduce') return true;
  if (motion === 'full') return false;
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export function formatOffset(offsetMs: number): string {
  if (offsetMs === 0) return '±0.0 s';
  const sign = offsetMs > 0 ? '+' : '−';
  return `${sign}${(Math.abs(offsetMs) / 1000).toFixed(1)} s`;
}

export function formatTime(ms: number | null): string {
  if (ms === null || !Number.isFinite(ms) || ms < 0) return '–:––';
  const total = Math.floor(ms / 1000);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
}
