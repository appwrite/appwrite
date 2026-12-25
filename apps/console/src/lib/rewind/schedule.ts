/** Rewind 2026 closes at the end of January 3, 2027. Shared cards stay up. */
export const REWIND_END_MS = Date.UTC(2027, 0, 3, 23, 59, 59, 999)

export function isRewindOver(now = Date.now()): boolean {
  return now > REWIND_END_MS
}
