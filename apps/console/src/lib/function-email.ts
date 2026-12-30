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

/**
 * Whether the plan allows the email trigger, read the way `isCronAllowed`
 * reads cron: plans that predate `functionsAllowEmail` allow it, while a plan
 * that has not loaded yet does not, and neither does the self-hosted plan on a
 * console with billing, where it is the fallback for a failed plan request.
 */
export function isFunctionEmailAllowed(
  plan: object | null | undefined,
  billing: boolean,
): boolean {
  if (!plan) return false
  if (billing && '$id' in plan && plan.$id === 'self-hosted') return false
  return !isFunctionEmailRefused(plan)
}

/**
 * Whether the plan is known to refuse the email trigger. Edge then refuses mail
 * even for a function that still has its trigger on.
 */
export function isFunctionEmailRefused(
  plan: object | null | undefined,
): boolean {
  return (
    !!plan &&
    'functionsAllowEmail' in plan &&
    plan.functionsAllowEmail === false
  )
}

/** Local part shown with an address. Edge accepts any local part. */
export const FUNCTION_EMAIL_LOCAL_PART = 'contact'

/** A DNS label is at most 63 characters. */
const MAX_DNS_LABEL_LENGTH = 63

/** Length of the random part of a suggested label. */
const SUGGESTION_SUFFIX_LENGTH = 6

const LABEL_CHARS = 'abcdefghijklmnopqrstuvwxyz0123456789'

function randomSuffix(): string {
  const bytes = new Uint8Array(SUGGESTION_SUFFIX_LENGTH)
  crypto.getRandomValues(bytes)
  let suffix = ''
  for (const byte of bytes) suffix += LABEL_CHARS[byte % LABEL_CHARS.length]
  return suffix
}

/**
 * Suggested label for a function's `{label}.{zone}` email domain: the
 * function name as a DNS label plus a random part, the way Function and Site
 * domains are suggested. Labels are stored as SMTP rules and first come first
 * served, so the random part keeps the suggestion free and hard to guess. The
 * user can change it before it is saved.
 */
export function suggestFunctionEmailLabel(
  name: string | null | undefined,
  suffix: string = randomSuffix(),
): string {
  let base = ''
  for (const char of (name ?? '').toLowerCase()) {
    const isLabelChar =
      (char >= 'a' && char <= 'z') || (char >= '0' && char <= '9')
    if (isLabelChar) base += char
    else if (base !== '' && !base.endsWith('-')) base += '-'
  }
  const maxBase = MAX_DNS_LABEL_LENGTH - suffix.length - 1
  base = base.slice(0, maxBase)
  while (base.endsWith('-')) base = base.slice(0, -1)
  return base === '' ? `mail-${suffix}` : `${base}-${suffix}`
}

/** The address shown for an email domain. Any local part works. */
export function functionEmailAddress(domain: string): string {
  return `${FUNCTION_EMAIL_LOCAL_PART}@${domain}`
}
