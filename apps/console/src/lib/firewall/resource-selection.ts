/** Resource scopes supported by Firewall rules. */
export const FIREWALL_RESOURCE_TYPES = [
  { value: 'api', label: 'API' },
  { value: 'functions', label: 'Functions' },
  { value: 'sites', label: 'Sites' },
] as const

export type FirewallResourceType =
  (typeof FIREWALL_RESOURCE_TYPES)[number]['value']

export function isFirewallResourceType(
  value: unknown,
): value is FirewallResourceType {
  return value === 'api' || value === 'functions' || value === 'sites'
}

export function parseFirewallResourceTypeSearch(
  value: unknown,
): FirewallResourceType | undefined {
  return isFirewallResourceType(value) ? value : undefined
}

/** Non-empty resource ID from a route search param, if present. */
export function parseFirewallResourceIdSearch(
  value: unknown,
): string | undefined {
  if (typeof value !== 'string') return undefined
  const trimmed = value.trim()
  return trimmed.length > 0 ? trimmed : undefined
}

export type FirewallResourceSelection = {
  resourceType: FirewallResourceType
  resourceId?: string
}

/**
 * Parse an explicit firewall resource from URL search.
 * Returns undefined when the URL does not name a complete resource (so callers
 * can restore a remembered selection instead of silently defaulting to API).
 */
export function parseFirewallListSearch(search: {
  resourceType?: unknown
  resourceId?: unknown
}): FirewallResourceSelection | undefined {
  const resourceType = parseFirewallResourceTypeSearch(search.resourceType)
  const resourceId = parseFirewallResourceIdSearch(search.resourceId)

  if (!resourceType) return undefined
  if (resourceType === 'api') return { resourceType: 'api' }
  if (!resourceId) return undefined
  return { resourceType, resourceId }
}

/**
 * Normalize firewall list scope from URL search.
 * Functions/sites require a resourceId; otherwise fall back to API.
 */
export function resolveFirewallListSearch(search: {
  resourceType?: unknown
  resourceId?: unknown
}): FirewallResourceSelection {
  return parseFirewallListSearch(search) ?? { resourceType: 'api' }
}

/** Search object for firewall list / create routes from a resource selection. */
export function firewallListSearch(selection: FirewallResourceSelection): {
  resourceType: FirewallResourceType
  resourceId?: string
} {
  if (selection.resourceType === 'api' || !selection.resourceId?.trim()) {
    return { resourceType: 'api' }
  }
  return {
    resourceType: selection.resourceType,
    resourceId: selection.resourceId.trim(),
  }
}

/**
 * Console path of the Firewall tab that lists a selection's rules: the
 * function or site Firewall tab, or the project Firewall page for the API.
 */
export function firewallTabPath(
  projectId: string,
  selection: FirewallResourceSelection,
): string {
  const { resourceType, resourceId } = firewallListSearch(selection)
  if (resourceType === 'functions') {
    return `/projects/${projectId}/functions/${resourceId}/firewall`
  }
  if (resourceType === 'sites') {
    return `/projects/${projectId}/sites/${resourceId}/firewall`
  }
  return `/projects/${projectId}/firewall`
}
