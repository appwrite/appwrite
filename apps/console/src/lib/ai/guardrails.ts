/**
 * What the Console knows about AI guardrails besides what the API returns: how
 * to name each type, action and target, and the limits of the create and
 * update routes.
 */

import {
  AIGuardrailAction,
  AIGuardrailPersonalDataType,
  AIGuardrailTarget,
  AIGuardrailType,
  type Models,
} from '@appwrite.io/console'
import {
  KeyRound,
  Regex,
  UserRound,
  WholeWord,
  type LucideIcon,
} from 'lucide-react'

/** Most guardrails of a project, and of an API key, a function or a site. */
export const AI_MAX_GUARDRAILS = 100
export const AI_MAX_GUARDRAILS_PER_RESOURCE = 10

/** Limits of the two lists of free strings. */
export const AI_GUARDRAIL_LIST_LIMITS = {
  regexPatterns: { max: 20, maxLength: 1024 },
  wordsList: { max: 100, maxLength: 128 },
} as const

/** IDs no guardrail can take: each is, or is held for, a type's path. */
export const RESERVED_GUARDRAIL_IDS: readonly string[] = [
  'secrets',
  'personal-data',
  'regex',
  'words',
  'access',
  'budget',
]

/** English source copy; translated at render. */
export const AI_GUARDRAIL_TYPES: {
  id: AIGuardrailType
  label: string
  description: string
  icon: LucideIcon
}[] = [
  {
    id: AIGuardrailType.Secrets,
    label: 'Secrets',
    description:
      'Finds API keys and tokens of popular services, JWTs, private keys and passwords in URLs.',
    icon: KeyRound,
  },
  {
    id: AIGuardrailType.PersonalData,
    label: 'Personal data',
    description:
      'Finds personal data (PII) by its shape, such as emails and card numbers.',
    icon: UserRound,
  },
  {
    id: AIGuardrailType.Regex,
    label: 'Regex',
    description: 'Finds what your regular expressions match.',
    icon: Regex,
  },
  {
    id: AIGuardrailType.Words,
    label: 'Words',
    description: 'Finds the words and phrases you list, whole and in any case.',
    icon: WholeWord,
  },
]

export function getAIGuardrailType(type: string) {
  return AI_GUARDRAIL_TYPES.find((item) => item.id === type)
}

/** English source copy; translated at render. */
export const AI_GUARDRAIL_ACTIONS: {
  id: AIGuardrailAction
  label: string
  description: string
  badge: 'info' | 'warning' | 'error'
}[] = [
  {
    id: AIGuardrailAction.Flag,
    label: 'Flag',
    description: 'Only reports it. The request goes through unchanged.',
    badge: 'info',
  },
  {
    id: AIGuardrailAction.Redact,
    label: 'Redact',
    description: 'Replaces it with [REDACTED]. The request goes through.',
    badge: 'warning',
  },
  {
    id: AIGuardrailAction.Block,
    label: 'Block',
    description: 'Refuses the request, or returns the answer without its text.',
    badge: 'error',
  },
]

/** What redacting personal data does instead. English source copy; translated at render. */
export const AI_PERSONAL_DATA_REDACT_DESCRIPTION =
  'Replaces it with a placeholder such as [EMAIL_1]. Input values are put back in the answer.'

/** English source copy; translated at render. */
export const AI_GUARDRAIL_TARGETS: {
  id: AIGuardrailTarget
  label: string
  description: string
}[] = [
  {
    id: AIGuardrailTarget.Input,
    label: 'Input',
    description: 'The messages, before they reach the model.',
  },
  {
    id: AIGuardrailTarget.Output,
    label: 'Output',
    description: 'The answer, before it is returned.',
  },
]

/** English source copy; translated at render. */
export const AI_PERSONAL_DATA_TYPES: {
  id: AIGuardrailPersonalDataType
  label: string
}[] = [
  { id: AIGuardrailPersonalDataType.Email, label: 'Email address' },
  { id: AIGuardrailPersonalDataType.Phone, label: 'Phone number' },
  { id: AIGuardrailPersonalDataType.CreditCard, label: 'Card number' },
  { id: AIGuardrailPersonalDataType.Iban, label: 'IBAN' },
  { id: AIGuardrailPersonalDataType.BankAccount, label: 'Bank account' },
  { id: AIGuardrailPersonalDataType.IpAddress, label: 'IP address' },
  { id: AIGuardrailPersonalDataType.Url, label: 'URL' },
  { id: AIGuardrailPersonalDataType.NationalId, label: 'National ID' },
  { id: AIGuardrailPersonalDataType.Passport, label: 'Passport number' },
  { id: AIGuardrailPersonalDataType.DateOfBirth, label: 'Date of birth' },
]

/**
 * Whether the API refuses streamed requests checked by the guardrail: a stream
 * sends the answer before it can be blocked or redacted.
 */
export function refusesStreams(guardrail: {
  action: string
  targets: readonly string[]
}): boolean {
  return (
    (guardrail.action === AIGuardrailAction.Block ||
      guardrail.action === AIGuardrailAction.Redact) &&
    guardrail.targets.includes(AIGuardrailTarget.Output)
  )
}

/** What a guardrail is created and updated with. Each type sends its own list only. */
export type AIGuardrailValues = {
  name: string
  personalDataTypes: AIGuardrailPersonalDataType[]
  regexPatterns: string[]
  wordsList: string[]
  /** Required, with no default: the API has none. */
  action: AIGuardrailAction | null
  targets: AIGuardrailTarget[]
}

/** The list a type looks for. Secrets have none. */
export const AI_GUARDRAIL_LIST_FIELDS = {
  [AIGuardrailType.Secrets]: null,
  [AIGuardrailType.PersonalData]: 'personalDataTypes',
  [AIGuardrailType.Regex]: 'regexPatterns',
  [AIGuardrailType.Words]: 'wordsList',
} as const

export function getAIGuardrailValues(
  guardrail: Models.AiGuardrail | null,
): AIGuardrailValues {
  return {
    name: guardrail?.name ?? '',
    personalDataTypes: guardrail?.personalDataTypes ?? [],
    regexPatterns: guardrail?.regexPatterns ?? [],
    wordsList: guardrail?.wordsList ?? [],
    action: guardrail?.action ?? null,
    // The API's default.
    targets: guardrail?.targets ?? [AIGuardrailTarget.Input],
  }
}

/** Whether the API would take the values: every list it needs has an entry. */
export function isAIGuardrailComplete(
  type: AIGuardrailType,
  values: AIGuardrailValues,
): boolean {
  const list = AI_GUARDRAIL_LIST_FIELDS[type]
  return (
    values.name.trim().length > 0 &&
    (list === null || values[list].length > 0) &&
    values.action !== null &&
    values.targets.length > 0
  )
}

/** The same entries in the same order: guardrails run in the order they are listed. */
export function isSameList(a: readonly string[], b: readonly string[]) {
  return a.length === b.length && a.every((item, index) => item === b[index])
}

const isSameSet = (a: readonly string[], b: readonly string[]) =>
  isSameList([...a].sort(), [...b].sort())

/** The params of an update that differ from the saved guardrail. */
export function getAIGuardrailChanges(
  guardrail: Models.AiGuardrail,
  values: AIGuardrailValues,
): Partial<AIGuardrailValues> {
  const changes: Partial<AIGuardrailValues> = {}
  const name = values.name.trim()
  if (name !== guardrail.name) changes.name = name
  if (values.action !== guardrail.action) changes.action = values.action
  if (!isSameSet(values.targets, guardrail.targets)) {
    changes.targets = values.targets
  }
  switch (guardrail.type) {
    case AIGuardrailType.PersonalData:
      if (!isSameSet(values.personalDataTypes, guardrail.personalDataTypes)) {
        changes.personalDataTypes = values.personalDataTypes
      }
      break
    case AIGuardrailType.Regex:
      if (!isSameList(values.regexPatterns, guardrail.regexPatterns)) {
        changes.regexPatterns = values.regexPatterns
      }
      break
    case AIGuardrailType.Words:
      if (!isSameList(values.wordsList, guardrail.wordsList)) {
        changes.wordsList = values.wordsList
      }
      break
  }
  return changes
}
