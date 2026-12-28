/** Public embed player (`/player` and `/player/:videoId`). */
export function isEmbedPlayerPath(
  pathname: string | null | undefined,
): boolean {
  if (!pathname) return false
  return pathname === '/player' || pathname.startsWith('/player/')
}
