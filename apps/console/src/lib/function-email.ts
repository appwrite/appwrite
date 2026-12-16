import type { Models } from '@appwrite.io/console'

/**
 * Inbound email (SMTP) trigger for Cloud functions.
 *
 * `emailEnabled` is opt-in (default false). While it is off, Edge rejects
 * RCPT for the function's addresses.
 */
export type FunctionWithEmail = Models.Function & {
  emailEnabled?: boolean
}

export function isFunctionEmailEnabled(
  func: FunctionWithEmail | null | undefined,
): boolean {
  return func?.emailEnabled === true
}

/** Local part of the default address. Edge accepts any local part. */
export const FUNCTION_EMAIL_LOCAL_PART = 'contact'

/** A DNS label is at most 63 characters. */
const MAX_DNS_LABEL_LENGTH = 63

/** Only `a-z` and `0-9`. */
function isAlphanumeric(value: string): boolean {
  for (const char of value) {
    const isDigit = char >= '0' && char <= '9'
    const isLower = char >= 'a' && char <= 'z'
    if (!isDigit && !isLower) return false
  }
  return value !== ''
}

/**
 * Appwrite-owned testing address, `contact@{functionId}-{projectId}.{zone}`.
 *
 * The function and project IDs share one DNS label, so the local part is
 * free: senders can use any mailbox name or plus-tag
 * (`orders+eu@{functionId}-{projectId}.{zone}`). DNS is case-insensitive, so
 * the label is lowercased; Edge matches IDs case-insensitively.
 *
 * The `-` joining the IDs is the label's only separator, so both IDs must be
 * letters and digits only: a `-` inside either ID gives the label a second
 * reading in another organization (`send-mail` in `my-app` and `send` in
 * `mail-my-app` both read `send-mail-my-app`), and Cloud refuses such a pair
 * (`DefaultAddress::isAddressable()`), so Edge answers 550 for it.
 *
 * `zone` is `_APP_DOMAIN_EMAIL` from console variables. Returns null when any
 * part is missing, when either ID holds anything but letters and digits, or
 * when the label passes 63 characters, so the console never shows an address
 * the region does not serve.
 */
export function buildFunctionEmailAddress(
  projectId: string | null | undefined,
  functionId: string | null | undefined,
  zone: string | null | undefined,
): string | null {
  const project = projectId?.trim().toLowerCase() ?? ''
  const fn = functionId?.trim().toLowerCase() ?? ''
  const domain = zone?.trim().toLowerCase() ?? ''
  if (project === '' || fn === '' || domain === '') return null

  if (!isAlphanumeric(project) || !isAlphanumeric(fn)) return null

  const label = `${fn}-${project}`
  if (label.length > MAX_DNS_LABEL_LENGTH) return null
  return `${FUNCTION_EMAIL_LOCAL_PART}@${label}.${domain}`
}
