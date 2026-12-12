import { FIREWALL_RESOURCE_TYPES } from './conditions'

/**
 * A platform-owned Firewall rule: on for every project until the project turns
 * it off. Served by `GET /v1/waf/managed-rules`.
 */
export type FirewallManagedRule = {
  $id: string
  name: string
  description: string
  /** Resource types the rule runs on, e.g. `['sites']`. */
  resourceTypes: string[]
  /** False when this project has turned the rule off. */
  enabled: boolean
}

export type FirewallManagedRuleList = {
  total: number
  managedRules: FirewallManagedRule[]
}

function parseManagedRule(value: unknown): FirewallManagedRule | null {
  if (!value || typeof value !== 'object') return null
  const raw = value as Record<string, unknown>
  if (typeof raw.$id !== 'string' || raw.$id === '') return null
  return {
    $id: raw.$id,
    name: typeof raw.name === 'string' && raw.name ? raw.name : raw.$id,
    description: typeof raw.description === 'string' ? raw.description : '',
    resourceTypes: Array.isArray(raw.resourceTypes)
      ? raw.resourceTypes.filter(
          (type): type is string => typeof type === 'string',
        )
      : [],
    // A rule is on unless the project turned it off.
    enabled: raw.enabled !== false,
  }
}

/** The list response, with missing fields defaulted like the SDK does for its models. */
export function parseManagedRuleList(value: unknown): FirewallManagedRuleList {
  const raw = (value && typeof value === 'object' ? value : {}) as Record<
    string,
    unknown
  >
  const managedRules = (Array.isArray(raw.managedRules) ? raw.managedRules : [])
    .map(parseManagedRule)
    .filter((rule): rule is FirewallManagedRule => rule !== null)
  return {
    total: typeof raw.total === 'number' ? raw.total : managedRules.length,
    managedRules,
  }
}

/** The list with one rule replaced by its updated version. */
export function withManagedRule(
  list: FirewallManagedRuleList,
  rule: FirewallManagedRule,
): FirewallManagedRuleList {
  return {
    ...list,
    managedRules: list.managedRules.map((existing) =>
      existing.$id === rule.$id ? rule : existing,
    ),
  }
}

/** English label for a resource type, to wrap in `t()`; unknown types show as sent. */
export function managedRuleResourceTypeLabel(resourceType: string): string {
  return (
    FIREWALL_RESOURCE_TYPES.find(({ value }) => value === resourceType)
      ?.label ?? resourceType
  )
}
