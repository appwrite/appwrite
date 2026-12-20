/** Where a guardrail is used: the API keys, functions and sites that have it. */

/** What can have guardrails. Each kind has its own list, and its own scope. */
export const GUARDRAIL_USER_KINDS = ['apiKeys', 'functions', 'sites'] as const

export type GuardrailUserKind = (typeof GUARDRAIL_USER_KINDS)[number]

/** The first few of a kind, and how many there are. */
export type GuardrailUsers = {
  total: number
  items: { $id: string; name: string }[]
}

/** A kind that can't be read, or that failed to load, is missing. */
export type GuardrailUsage = Partial<Record<GuardrailUserKind, GuardrailUsers>>

/** The kinds that use the guardrail. */
export const getUsedKinds = (usage: GuardrailUsage): GuardrailUserKind[] =>
  GUARDRAIL_USER_KINDS.filter((kind) => (usage[kind]?.total ?? 0) > 0)

/** Every kind is known, so what isn't listed doesn't use the guardrail. */
export const isUsageComplete = (usage: GuardrailUsage): boolean =>
  GUARDRAIL_USER_KINDS.every((kind) => usage[kind] !== undefined)
