import { COVER_LUCIDE_ICON_PREFIX } from '@/lib/cover-generator/lucide-icons'

export const COVER_LUCIDE_ICON_NAME_PATTERN = /^[a-z0-9]+(?:-[a-z0-9]+)*$/

export function isCoverLucideIconValue(value: string | undefined): value is string {
  return value?.startsWith(COVER_LUCIDE_ICON_PREFIX) ?? false
}

export function parseCoverLucideIconName(value: string | undefined): string | null {
  if (!isCoverLucideIconValue(value)) return null

  const name = value.slice(COVER_LUCIDE_ICON_PREFIX.length).trim()
  if (!name || !COVER_LUCIDE_ICON_NAME_PATTERN.test(name)) return null

  return name
}
