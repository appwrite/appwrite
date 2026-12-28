import { WafRuleAction } from '@appwrite.io/console'

/**
 * How many people a firewall rule can stop, judged from its conditions. It
 * can't see traffic, so it says what to check, not whether a rule is right.
 */
export type FirewallRuleReach = {
  /** The rule isn't tied to one attacker: real customers will match it. */
  broad: boolean
  /** What to know or check before creating the rule, most important first. */
  notes: string[]
}

/** Who a condition matches, from one attacker to everyone. */
const BREADTHS = ['address', 'range', 'client', 'network', 'everyone'] as const
type Breadth = (typeof BREADTHS)[number]

type Match = { breadth: Breadth; endpoint: boolean }

const MATCHING_METHODS = new Set([
  'equal',
  'contains',
  'startsWith',
  'endsWith',
])

/** Attributes every customer of a provider, or of many, has in common. */
const NETWORK_ATTRIBUTES = new Set([
  'isp',
  'autonomousSystemNumber',
  'autonomousSystemOrganization',
  'connectionOrganization',
  'connectionUsageType',
])

function narrowest(breadths: Breadth[]): Breadth {
  return BREADTHS.find((b) => breadths.includes(b)) ?? 'everyone'
}

function widest(breadths: Breadth[]): Breadth {
  return [...BREADTHS].reverse().find((b) => breadths.includes(b)) ?? 'everyone'
}

/** One IPv6 /64 is one home or server, as one IPv4 address is. */
function addressBreadth(value: string): Breadth {
  const [address = '', prefix] = value.trim().split('/')
  if (!address) return 'everyone'
  if (prefix === undefined) return 'address'
  const bits = Number(prefix)
  if (!prefix || !Number.isInteger(bits)) return 'everyone'
  const [one, some] = address.includes(':') ? [64, 48] : [32, 24]
  return bits >= one ? 'address' : bits >= some ? 'range' : 'everyone'
}

/**
 * True for a user agent current browsers send. Chrome and the browsers built
 * on it report only their major version (`Chrome/143.0.0.0`), so a full
 * version is a script pretending to be one.
 */
function isBrowserUserAgent(value: string): boolean {
  return (
    value.includes('.0.0.0 ') ||
    value.includes('Gecko/20100101 Firefox/') ||
    (value.includes('Version/') && value.includes(' Safari/'))
  )
}

function valueBreadth(
  attribute: string,
  method: string,
  value: string,
): Breadth {
  if (attribute === 'ip') {
    return method === 'equal' ? addressBreadth(value) : 'network'
  }
  if (attribute === 'userAgent') {
    if (method !== 'equal') return 'network'
    return isBrowserUserAgent(value) ? 'everyone' : 'client'
  }
  if (NETWORK_ATTRIBUTES.has(attribute)) return 'network'
  if (
    method === 'equal' &&
    (attribute === 'cookie' ||
      attribute.startsWith('headers.') ||
      attribute.startsWith('query.'))
  ) {
    return 'client'
  }
  return 'everyone'
}

/** `/` and `/v1` are the whole API, not one endpoint. */
function isEndpoint(attribute: string, value: string): boolean {
  return attribute === 'path' && value.split('/').filter(Boolean).length > 1
}

function matchOf(condition: unknown): Match {
  let item = condition
  if (typeof item === 'string') {
    try {
      item = JSON.parse(item) as unknown
    } catch {
      item = null
    }
  }
  if (!item || typeof item !== 'object') {
    return { breadth: 'everyone', endpoint: false }
  }
  const { method, attribute, values } = item as {
    method?: unknown
    attribute?: unknown
    values?: unknown
  }
  const list = Array.isArray(values) ? (values as unknown[]) : []
  if (method === 'and') return every(list)
  if (method === 'or') {
    const matches = list.map(matchOf)
    return {
      breadth: widest(matches.map((m) => m.breadth)),
      endpoint: matches.length > 0 && matches.every((m) => m.endpoint),
    }
  }
  const name = String(attribute ?? '')
  // "Not equal" and "is empty" match everyone but a few.
  if (!MATCHING_METHODS.has(String(method)) || list.length === 0) {
    return { breadth: 'everyone', endpoint: false }
  }
  // Several values in one condition match any of them.
  const texts = list.map(String)
  return {
    breadth: widest(
      texts.map((value) => valueBreadth(name, String(method), value)),
    ),
    endpoint: texts.every((value) => isEndpoint(name, value)),
  }
}

/** Conditions side by side must all match, so the narrowest one decides. */
function every(conditions: unknown[]): Match {
  const matches = conditions.map(matchOf)
  return {
    breadth: narrowest(matches.map((m) => m.breadth)),
    endpoint: matches.some((m) => m.endpoint),
  }
}

/**
 * The reach of a Console rule: `conditions` as the API takes them, all of
 * which must match. A bypass stops nobody, so it has no notes.
 */
export function consoleRuleReach(
  action: string,
  conditions: unknown[],
): FirewallRuleReach {
  if (action === WafRuleAction.Bypass) return { broad: false, notes: [] }

  const { breadth, endpoint } = every(conditions)

  if (action === WafRuleAction.RateLimit) {
    const notes = [
      'People behind one address, like an office or a school, share its limit.',
    ]
    const broad =
      !endpoint && BREADTHS.indexOf(breadth) >= BREADTHS.indexOf('network')
    if (broad) {
      notes.unshift(
        'The Console sends many requests for one page, so a limit on the whole API slows real customers. Add a path.',
      )
    }
    return { broad, notes }
  }

  const notes: string[] = []
  switch (breadth) {
    case 'everyone':
      notes.push(
        endpoint
          ? 'Matches everyone who calls this path, not one attacker. Add an IP address only the attacker uses, or limit the rate instead.'
          : 'Matches everyone who uses the Console, operators included. Add an IP address only the attacker uses.',
      )
      break
    case 'network':
      notes.push(
        endpoint
          ? 'Real customers share this network or client, and this path stops working for them too.'
          : 'Real customers share this network or client, and lose the whole Console. Add a path, or use the exact IP address.',
      )
      break
    case 'client':
      notes.push('Check that no real browser, SDK or CLI sends the same value.')
      break
    case 'range':
      notes.push(
        'Covers a range of addresses. Check that no customer is on one of them.',
      )
      break
    case 'address':
      break
  }
  if (breadth === 'address' || breadth === 'range') {
    notes.push(
      endpoint
        ? 'Stops this path for everyone on this address. The rest of the Console keeps working for them.'
        : 'Stops everyone on this address from using the Console, also people who already have an account. To stop only new accounts, add method POST and path /v1/account.',
    )
    notes.push(
      'Addresses move between people, so delete the rule when the attack is over.',
    )
  }
  if (action === WafRuleAction.Challenge) {
    notes.push("The Console can't show a challenge, so this blocks like Deny.")
  }
  return { broad: breadth === 'everyone' || breadth === 'network', notes }
}
