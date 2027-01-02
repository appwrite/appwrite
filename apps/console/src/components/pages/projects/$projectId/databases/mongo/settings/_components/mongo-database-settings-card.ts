import type { Models } from '@appwrite.io/console' // pragma: allowlist secret
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'

export type MongoDatabaseSettingsCardProps = {
  projectId: string
  databaseId: string
  database: Models.DedicatedDatabase
  /** Permission plus the operations lock (provisioning, upgrading, ...). */
  canWrite: boolean
  /** Why writes are off: no permission, or the lock's own message. */
  writeReason?: string
}

/**
 * Disabled state and its reason for a settings card action. The reason is
 * shown in a tooltip, so a disabled control always says why.
 */
export function useMongoSettingsWriteAccess(
  canWrite: boolean,
  writeReason: string | undefined,
  isPending: boolean,
) {
  const t = useT()
  const writeDisabled = !canWrite || isPending
  const writeTooltip = !canWrite
    ? (writeReason ??
      t("You don't have permission to change database settings."))
    : undefined
  return { writeDisabled, writeTooltip }
}

/**
 * Reason an Update button is disabled: no access first, then no changes, then
 * a field value the API would reject.
 */
export function updateDisabledReason(
  writeTooltip: string | undefined,
  dirty: boolean,
  t: (text: string) => string,
  invalidReason?: string,
): string | undefined {
  if (writeTooltip) return writeTooltip
  if (!dirty) return t('No changes to save.')
  return invalidReason
}

/** Whether a numeric field holds a whole number from `min` to `max`. */
export function isWholeNumberInRange(value: string, min: number, max: number) {
  const trimmed = value.trim()
  if (trimmed === '') return false
  const parsed = Number(trimmed)
  return Number.isInteger(parsed) && parsed >= min && parsed <= max
}

/** Why a numeric field's value is rejected, naming the range it accepts. */
export function rangeReason(
  min: number,
  max: number,
  t: (text: string) => string,
) {
  return t('Enter a value between {min} and {max}.')
    .replace('{min}', min.toLocaleString(getIntlLocale()))
    .replace('{max}', max.toLocaleString(getIntlLocale()))
}
