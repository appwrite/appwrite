import { WafRuleAction } from '@appwrite.io/console'
import {
  FIREWALL_RATE_LIMIT_INTERVAL_MAX,
  FIREWALL_RATE_LIMIT_KEYS,
  FIREWALL_RATE_LIMIT_STRATEGIES,
  MAX_BUCKET_SIZE_MAX,
  type FirewallRateLimitKey,
  type FirewallRateLimitStrategy,
} from '@/lib/firewall/actions'
import type { AdminActionSearch } from './search'

/**
 * Actions a link can fill in. Not a bypass or a redirect: a link sent to an
 * operator could let an attacker through, or send people to another site. Not
 * a challenge either: the Console can't show one, so it blocks like a deny.
 */
export const RULE_LINK_ACTIONS = [
  WafRuleAction.Deny,
  WafRuleAction.RateLimit,
] as const

export type RuleLinkAction = (typeof RULE_LINK_ACTIONS)[number]

/** One condition as the API takes it. */
export type RuleCondition = {
  method: string
  attribute: string
  values: unknown[]
}

export type RuleRateLimit = {
  limit: number
  interval: number
  key: FirewallRateLimitKey
  strategy: FirewallRateLimitStrategy
  maxBucketSize: number
}

/** The parts of a new Console rule that a link fills in. */
export type RulePreset = {
  action?: RuleLinkAction
  name?: string
  description?: string
  priority?: number
  conditions?: RuleCondition[]
  rateLimit?: Partial<RuleRateLimit>
}

const NAME_MAX = 128
const DESCRIPTION_MAX = 1024
const PRIORITY_MAX = 100000

export function isRuleLinkAction(action: string): action is RuleLinkAction {
  return (RULE_LINK_ACTIONS as readonly string[]).includes(action)
}

function wholeNumber(value: unknown, min: number, max: number) {
  if (value === undefined || value === null || value === '') return undefined
  const number = Number(value)
  return Number.isInteger(number) && number >= min && number <= max
    ? number
    : undefined
}

/**
 * Plain conditions only. One the form can't read, or an `and` / `or` group,
 * drops them all: without it the rule would match more than the link meant.
 */
function linkConditions(value: unknown): RuleCondition[] | undefined {
  if (!Array.isArray(value) || value.length === 0) return undefined
  const conditions: RuleCondition[] = []
  for (const item of value as unknown[]) {
    if (!item || typeof item !== 'object') return undefined
    const { method, attribute, values = [] } = item as Partial<RuleCondition>
    if (typeof method !== 'string' || typeof attribute !== 'string')
      return undefined
    if (!method || !attribute || !Array.isArray(values)) return undefined
    if (values.some((v) => typeof v !== 'string' && typeof v !== 'number'))
      return undefined
    conditions.push({ method, attribute, values })
  }
  return conditions
}

function linkRateLimit(value: unknown): Partial<RuleRateLimit> | undefined {
  if (!value || typeof value !== 'object') return undefined
  const config = value as Record<string, unknown>
  return {
    limit: wholeNumber(config.limit, 1, Number.MAX_SAFE_INTEGER),
    interval: wholeNumber(config.interval, 1, FIREWALL_RATE_LIMIT_INTERVAL_MAX),
    key: FIREWALL_RATE_LIMIT_KEYS.find((k) => k.value === config.key)?.value,
    strategy: FIREWALL_RATE_LIMIT_STRATEGIES.find(
      (s) => s.value === config.strategy,
    )?.value,
    maxBucketSize: wholeNumber(config.maxBucketSize, 1, MAX_BUCKET_SIZE_MAX),
  }
}

/** What `?action=rule` fills in. Anything it can't read stays at its default. */
export function rulePresetFromSearch(search: AdminActionSearch): RulePreset {
  const action =
    search.rule && isRuleLinkAction(search.rule) ? search.rule : undefined
  return {
    action,
    name: search.name?.slice(0, NAME_MAX),
    description: search.description?.slice(0, DESCRIPTION_MAX),
    priority: wholeNumber(search.priority, -PRIORITY_MAX, PRIORITY_MAX),
    conditions: linkConditions(search.conditions),
    rateLimit:
      action === WafRuleAction.RateLimit
        ? linkRateLimit(search.config)
        : undefined,
  }
}

/** The URL search that opens the rule form filled in with `preset`. */
export function ruleLinkSearch(preset: RulePreset) {
  return {
    action: 'rule' as const,
    rule: preset.action,
    name: preset.name?.trim(),
    description: preset.description?.trim(),
    priority:
      preset.priority === undefined ? undefined : String(preset.priority),
    conditions: preset.conditions,
    config: preset.rateLimit,
  } satisfies AdminActionSearch
}

/**
 * The rule to start from for one IP address: refuse new email sign-ups. People
 * who already have an account on the address keep using the Console, so an
 * operator widens it only after checking who else is there.
 */
export function signUpRulePreset(ip: string): RulePreset {
  return {
    action: WafRuleAction.Deny,
    name: `Block sign-ups from ${ip}`,
    conditions: [
      { method: 'equal', attribute: 'ip', values: [ip] },
      { method: 'equal', attribute: 'method', values: ['POST'] },
      { method: 'equal', attribute: 'path', values: ['/v1/account'] },
    ],
  }
}
