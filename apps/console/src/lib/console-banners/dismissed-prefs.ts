/**
 * Lightweight reader for `console.dismissedBanners` prefs so marketing/header
 * banners do not pull the full 4.5k-line `user-prefs-keys.ts` into the root chunk.
 */

export const USER_PREFS_KEY_DISMISSED_BANNERS = 'console.dismissedBanners'

export function parseDismissedBannerIds(
  prefs: Record<string, unknown> | null | undefined,
): string[] {
  const raw = prefs?.[USER_PREFS_KEY_DISMISSED_BANNERS]
  if (typeof raw === 'string') {
    return raw ? raw.split(',').filter(Boolean) : []
  }
  if (Array.isArray(raw)) {
    return raw.filter((id): id is string => typeof id === 'string')
  }
  return []
}

export function isConsoleBannerDismissed(
  prefs: Record<string, unknown> | null | undefined,
  bannerId: string,
): boolean {
  return parseDismissedBannerIds(prefs).includes(bannerId)
}
