import type { Models } from '@appwrite.io/console'

// Newer than the pinned SDK; absent on servers that do not report it.
type DomainWithVerification = Models.Domain & {
  registrantVerificationEmail?: string | null
  registrantVerificationDeadline?: string | null
}

export type RegistrantVerification = {
  email: string
  deadline: Date
  overdue: boolean
}

/** The registrant's pending email verification, or null when there is none. */
export function getRegistrantVerification(
  domain: DomainWithVerification,
  now: number,
): RegistrantVerification | null {
  const deadline = Date.parse(domain.registrantVerificationDeadline ?? '')
  if (Number.isNaN(deadline)) return null

  return {
    email: domain.registrantVerificationEmail ?? '',
    deadline: new Date(deadline),
    overdue: deadline < now,
  }
}
