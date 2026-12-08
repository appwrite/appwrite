import { Query } from '@appwrite.io/console'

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

/**
 * Condition attributes shown in the rule builder, grouped for the picker.
 * Kept in sync with the backend Firewall `ALLOWED` attribute list so a rule the
 * console can build is always one the server will accept.
 */
export const FIREWALL_CONDITION_ATTRIBUTE_GROUPS = [
  {
    label: 'Request',
    attributes: [
      { value: 'host', label: 'Hostname' },
      { value: 'path', label: 'Path' },
      { value: 'method', label: 'Method' },
      { value: 'protocol', label: 'Protocol' },
      { value: 'headers', label: 'Header' },
      { value: 'query', label: 'Query parameter' },
      { value: 'queryKeys', label: 'Query parameter name' },
      { value: 'accept', label: 'Accept' },
      { value: 'acceptLanguage', label: 'Accept-Language' },
      { value: 'cookie', label: 'Cookie' },
    ],
  },
  {
    label: 'Client',
    attributes: [
      { value: 'ip', label: 'IP address' },
      { value: 'os', label: 'Operating system' },
      { value: 'browser', label: 'Browser' },
      { value: 'userAgent', label: 'User agent' },
    ],
  },
  {
    label: 'Authentication',
    attributes: [
      { value: 'sessionAge', label: 'Session age' },
      { value: 'mfaAge', label: 'MFA age' },
    ],
  },
  {
    label: 'Location',
    attributes: [
      { value: 'country', label: 'Country' },
      { value: 'continent', label: 'Continent' },
      { value: 'city', label: 'City' },
      { value: 'state', label: 'State' },
      { value: 'postalCode', label: 'Postal code' },
      { value: 'latitude', label: 'Latitude' },
      { value: 'longitude', label: 'Longitude' },
      { value: 'timeZone', label: 'Time zone' },
      { value: 'weatherCode', label: 'Weather code' },
    ],
  },
  {
    label: 'Network',
    attributes: [
      { value: 'isp', label: 'ISP' },
      { value: 'autonomousSystemNumber', label: 'AS number' },
      {
        value: 'autonomousSystemOrganization',
        label: 'AS organization',
      },
      { value: 'connectionType', label: 'Connection type' },
      { value: 'connectionUsageType', label: 'Connection usage type' },
      {
        value: 'connectionOrganization',
        label: 'Connection organization',
      },
    ],
  },
] as const

/** One attribute entry (value + display label) from any picker group. */
export type FirewallConditionAttributeDef =
  (typeof FIREWALL_CONDITION_ATTRIBUTE_GROUPS)[number]['attributes'][number]

/** Flat list of condition attributes (lookups, validation). */
export const FIREWALL_CONDITION_ATTRIBUTES: ReadonlyArray<FirewallConditionAttributeDef> =
  FIREWALL_CONDITION_ATTRIBUTE_GROUPS.flatMap(
    (group) => group.attributes as ReadonlyArray<FirewallConditionAttributeDef>,
  )

export type FirewallConditionAttribute = FirewallConditionAttributeDef['value']

/**
 * Attributes gated behind the premium Geo DB addon (enforced server-side).
 * Mirrors the backend Firewall `PREMIUM` list; the server compares
 * case-insensitively, so the camelCase values here map 1:1 to its lowercase
 * entries.
 */
export const FIREWALL_PREMIUM_ATTRIBUTES = new Set<FirewallConditionAttribute>([
  'city',
  'state',
  'postalCode',
  'latitude',
  'longitude',
  'timeZone',
  'weatherCode',
  'isp',
  'autonomousSystemNumber',
  'autonomousSystemOrganization',
  'connectionType',
  'connectionUsageType',
  'connectionOrganization',
])

export function isPremiumAttribute(
  attribute: FirewallConditionAttribute,
): boolean {
  return FIREWALL_PREMIUM_ATTRIBUTES.has(attribute)
}

/**
 * Attributes that target a user-named key. The API attribute is the prefix +
 * the key, e.g. `headers.x-custom` / `query.token` (keys are matched
 * case-insensitively server-side, so they are lowercased here).
 */
const DYNAMIC_KEY_PREFIXES = {
  headers: 'headers.',
  query: 'query.',
} as const

export type FirewallDynamicKeyAttribute = keyof typeof DYNAMIC_KEY_PREFIXES

export function isDynamicKeyAttribute(
  attribute: FirewallConditionAttribute,
): attribute is FirewallDynamicKeyAttribute {
  return attribute in DYNAMIC_KEY_PREFIXES
}

/** Normalize a user-typed key: trim, lowercase, drop a pasted-in prefix. */
export function normalizeConditionKey(
  attribute: FirewallDynamicKeyAttribute,
  key: string,
): string {
  let normalized = key.trim().toLowerCase()
  const prefix = DYNAMIC_KEY_PREFIXES[attribute]
  if (normalized.startsWith(prefix)) {
    normalized = normalized.slice(prefix.length)
  }
  return normalized
}

/**
 * API attribute string for a draft: prefixed key for headers/query
 * (null while the key is still empty), the attribute itself otherwise.
 */
export function resolveConditionAttribute(draft: {
  attribute: FirewallConditionAttribute
  key?: string
}): string | null {
  if (!isDynamicKeyAttribute(draft.attribute)) return draft.attribute
  const key = normalizeConditionKey(draft.attribute, draft.key ?? '')
  return key ? `${DYNAMIC_KEY_PREFIXES[draft.attribute]}${key}` : null
}

/**
 * Operators mirror the usage `listEvents` filter operators so rule conditions
 * and affected-traffic estimations speak the same language.
 * `isNull` / `isNotNull` take no value.
 */
export const FIREWALL_CONDITION_OPERATORS = [
  { value: 'equal', label: 'Equals' },
  { value: 'notEqual', label: 'Not equal' },
  { value: 'contains', label: 'Contains' },
  { value: 'notContains', label: 'Does not contain' },
  { value: 'startsWith', label: 'Starts with' },
  { value: 'endsWith', label: 'Ends with' },
  { value: 'greaterThan', label: 'Greater than' },
  { value: 'greaterThanEqual', label: 'Greater than or equal' },
  { value: 'lessThan', label: 'Less than' },
  { value: 'lessThanEqual', label: 'Less than or equal' },
  { value: 'isNull', label: 'Is empty', noValue: true },
  { value: 'isNotNull', label: 'Is not empty', noValue: true },
] as const

export type FirewallConditionOperator =
  (typeof FIREWALL_CONDITION_OPERATORS)[number]['value']

export type FirewallConditionOperatorDef = {
  value: FirewallConditionOperator
  label: string
  noValue?: boolean
}

/** Operators that filter on the value being absent - no value input is shown. */
const NO_VALUE_OPERATORS = new Set<FirewallConditionOperator>([
  'isNull',
  'isNotNull',
])

/** Text-matching operators only apply to free-text attributes. */
const TEXT_MATCH_OPERATORS = new Set<FirewallConditionOperator>([
  'contains',
  'notContains',
  'startsWith',
  'endsWith',
])

export function isNoValueOperator(
  operator: FirewallConditionOperator,
): boolean {
  return NO_VALUE_OPERATORS.has(operator)
}

export function isTextMatchOperator(
  operator: FirewallConditionOperator,
): boolean {
  return TEXT_MATCH_OPERATORS.has(operator)
}

/**
 * Operators the firewall checks against every value of a condition: equal and
 * contains match any of them, notEqual and notContains match none of them.
 * Prefix, suffix and numeric operators read only the first value.
 */
const MULTI_VALUE_OPERATORS = new Set<FirewallConditionOperator>([
  'equal',
  'notEqual',
  'contains',
  'notContains',
])

export function acceptsMultipleValues(
  operator: FirewallConditionOperator,
): boolean {
  return MULTI_VALUE_OPERATORS.has(operator)
}

/**
 * The values a draft holds. A draft keeps several values one per line in
 * `value`; newlines never occur inside an IP, path, ASN or user agent.
 */
export function conditionDraftValues(value: string): string[] {
  return value
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line.length > 0)
}

/** HTTP methods selectable for the method condition attribute. */
export const FIREWALL_HTTP_METHODS = [
  'GET',
  'POST',
  'PUT',
  'PATCH',
  'DELETE',
  'OPTIONS',
  'HEAD',
] as const

export type FirewallHttpMethod = (typeof FIREWALL_HTTP_METHODS)[number]

/** Free-text attributes get the full usage `listEvents` operator set. */
const FREE_TEXT_OPERATORS: ReadonlyArray<FirewallConditionOperator> = [
  'equal',
  'notEqual',
  'contains',
  'startsWith',
  'endsWith',
  'isNull',
  'isNotNull',
]

/**
 * Attributes matched only by exact value or presence: coordinates (matched as
 * strings, so text ops would compare lexicographically) and opaque numeric ids
 * like the AS number, where contains / startsWith / endsWith are meaningless.
 */
const EQUALITY_OPERATORS: ReadonlyArray<FirewallConditionOperator> = [
  'equal',
  'notEqual',
  'isNull',
  'isNotNull',
]

/**
 * Integer-seconds attributes. Null without a session (guests, API keys), and
 * relational operators never match null, so presence checks are offered too.
 */
const SECONDS_OPERATORS: ReadonlyArray<FirewallConditionOperator> = [
  'greaterThan',
  'greaterThanEqual',
  'lessThan',
  'lessThanEqual',
  'isNull',
  'isNotNull',
]

const SECONDS_ATTRIBUTES = new Set<FirewallConditionAttribute>([
  'sessionAge',
  'mfaAge',
])

export function isSecondsAttribute(
  attribute: FirewallConditionAttribute,
): boolean {
  return SECONDS_ATTRIBUTES.has(attribute)
}

/** Sites requests carry no user session, so session and MFA age never apply. */
export function isAttributeAvailable(
  attribute: FirewallConditionAttribute,
  resourceType: FirewallResourceType,
): boolean {
  return !(resourceType === 'sites' && SECONDS_ATTRIBUTES.has(attribute))
}

/** Non-negative whole number of seconds, or null. */
function parseSeconds(value: string): number | null {
  const trimmed = value.trim()
  if (!trimmed) return null
  const seconds = Number(trimmed)
  return Number.isSafeInteger(seconds) && seconds >= 0 ? seconds : null
}

/**
 * Operators offered per attribute. All values also exist in usage `listEvents`
 * so affected-traffic estimates stay accurate.
 * - Free text (everything not listed below): full set. For `ip`, CIDR blocks
 *   only match on equal / not equal (other operators fall back to string
 *   comparison).
 * - `method`: enum-backed, equality + presence only (no text matching).
 * - `country` / `continent`: picker-backed, basic set (equal / not equal /
 *   contains / does not contain). `notContains` has no usage equivalent, so it
 *   is skipped in affected-traffic estimation
 *   (see buildFirewallConditionUsageQueries).
 */
const OPERATORS_BY_ATTRIBUTE: Record<
  FirewallConditionAttribute,
  ReadonlyArray<FirewallConditionOperator>
> = {
  ip: FREE_TEXT_OPERATORS,
  host: FREE_TEXT_OPERATORS,
  path: FREE_TEXT_OPERATORS,
  protocol: FREE_TEXT_OPERATORS,
  headers: FREE_TEXT_OPERATORS,
  query: FREE_TEXT_OPERATORS,
  queryKeys: FREE_TEXT_OPERATORS,
  accept: FREE_TEXT_OPERATORS,
  acceptLanguage: FREE_TEXT_OPERATORS,
  cookie: FREE_TEXT_OPERATORS,
  city: FREE_TEXT_OPERATORS,
  state: FREE_TEXT_OPERATORS,
  postalCode: FREE_TEXT_OPERATORS,
  // latitude / longitude are numeric coordinates the WAF matches as strings, so
  // text matching (contains / startsWith / endsWith) would silently do
  // lexicographic comparison — they get equality + presence only.
  latitude: EQUALITY_OPERATORS,
  longitude: EQUALITY_OPERATORS,
  timeZone: FREE_TEXT_OPERATORS,
  // weatherCode is an alphanumeric code (e.g. "USCA0746"), not a number, so the
  // prefix (country) makes contains / startsWith genuinely useful.
  weatherCode: FREE_TEXT_OPERATORS,
  isp: FREE_TEXT_OPERATORS,
  // AS number is an opaque identifier exposed as a string (e.g. "15169");
  // prefix / range matching on it is meaningless, so equality + presence only.
  autonomousSystemNumber: EQUALITY_OPERATORS,
  autonomousSystemOrganization: FREE_TEXT_OPERATORS,
  connectionType: FREE_TEXT_OPERATORS,
  connectionUsageType: FREE_TEXT_OPERATORS,
  connectionOrganization: FREE_TEXT_OPERATORS,
  os: FREE_TEXT_OPERATORS,
  browser: FREE_TEXT_OPERATORS,
  userAgent: FREE_TEXT_OPERATORS,
  sessionAge: SECONDS_OPERATORS,
  mfaAge: SECONDS_OPERATORS,
  method: ['equal', 'notEqual', 'isNull', 'isNotNull'],
  country: ['equal', 'notEqual', 'contains', 'notContains'],
  continent: ['equal', 'notEqual', 'contains', 'notContains'],
}

/** Operators available for a given attribute (display order is preserved). */
export function getOperatorsForAttribute(
  attribute: FirewallConditionAttribute,
): ReadonlyArray<FirewallConditionOperatorDef> {
  const allowed = new Set(OPERATORS_BY_ATTRIBUTE[attribute])
  return FIREWALL_CONDITION_OPERATORS.filter((op) => allowed.has(op.value))
}

export function isOperatorAllowedForAttribute(
  attribute: FirewallConditionAttribute,
  operator: FirewallConditionOperator,
): boolean {
  return getOperatorsForAttribute(attribute).some((op) => op.value === operator)
}

/** `equal` where allowed, else the attribute's first operator. */
export function defaultOperatorForAttribute(
  attribute: FirewallConditionAttribute,
): FirewallConditionOperator {
  return isOperatorAllowedForAttribute(attribute, 'equal')
    ? 'equal'
    : OPERATORS_BY_ATTRIBUTE[attribute][0]
}

export type FirewallConditionDraft = {
  id: string
  attribute: FirewallConditionAttribute
  operator: FirewallConditionOperator
  value: string
  /** Header name / query parameter name for dynamic-key attributes. */
  key?: string
}

export type ParsedFirewallCondition = {
  attribute: string
  operator: string
  values: string[]
}

export function createEmptyConditionDraft(): FirewallConditionDraft {
  return {
    id: `cond_${Math.random().toString(36).slice(2, 10)}`,
    attribute: 'path',
    operator: 'equal',
    value: '',
  }
}

/**
 * A draft is complete when it will actually serialize into a query:
 * dynamic-key attributes (headers / query) always need a key, no-value
 * operators (is empty / is not empty) need nothing else, every other
 * operator needs a non-empty value. Incomplete drafts are silently dropped
 * by `serializeFirewallConditions`, so callers should block submit on them.
 */
export function isConditionDraftComplete(
  draft: FirewallConditionDraft,
): boolean {
  if (resolveConditionAttribute(draft) == null) return false
  if (isNoValueOperator(draft.operator)) return true
  if (isSecondsAttribute(draft.attribute)) {
    return parseSeconds(draft.value) != null
  }
  return conditionDraftValues(draft.value).length > 0
}

/**
 * True when every condition would serialize (nothing gets silently dropped)
 * and applies to the rule's resource type.
 */
export function areFirewallConditionsComplete(
  drafts: FirewallConditionDraft[],
  resourceType: FirewallResourceType,
): boolean {
  return drafts.every(
    (draft) =>
      isConditionDraftComplete(draft) &&
      isAttributeAvailable(draft.attribute, resourceType),
  )
}

/** Attributes whose values are uppercase geo codes (US, EU, ...). */
const UPPERCASE_VALUE_ATTRIBUTES = new Set<FirewallConditionAttribute>([
  'country',
  'continent',
])

function buildQueryString(draft: FirewallConditionDraft): string | null {
  const attribute = resolveConditionAttribute(draft)
  if (!attribute) return null

  if (isNoValueOperator(draft.operator)) {
    return draft.operator === 'isNotNull'
      ? Query.isNotNull(attribute)
      : Query.isNull(attribute)
  }

  if (isSecondsAttribute(draft.attribute)) {
    const seconds = parseSeconds(draft.value)
    if (seconds == null) return null
    switch (draft.operator) {
      case 'greaterThanEqual':
        return Query.greaterThanEqual(attribute, seconds)
      case 'lessThan':
        return Query.lessThan(attribute, seconds)
      case 'lessThanEqual':
        return Query.lessThanEqual(attribute, seconds)
      case 'greaterThan':
      default:
        return Query.greaterThan(attribute, seconds)
    }
  }

  const values = conditionDraftValues(draft.value).map((line) =>
    UPPERCASE_VALUE_ATTRIBUTES.has(draft.attribute) ? line.toUpperCase() : line,
  )
  if (values.length === 0) return null
  // Operators that read one value keep only the first line.
  const value = values[0]

  switch (draft.operator) {
    case 'equal':
      return Query.equal(attribute, values.length > 1 ? values : value)
    case 'notEqual':
      return Query.notEqual(attribute, values.length > 1 ? values : value)
    case 'contains':
      return Query.contains(attribute, values.length > 1 ? values : value)
    case 'notContains':
      return Query.notContains(attribute, values.length > 1 ? values : value)
    case 'startsWith':
      return Query.startsWith(attribute, value)
    case 'endsWith':
      return Query.endsWith(attribute, value)
    default:
      return Query.equal(attribute, value)
  }
}

/**
 * Build the conditions payload for create/update rule calls.
 * The SDK types this as a string, but the API expects an array of Query strings.
 */
export function serializeFirewallConditions(
  drafts: FirewallConditionDraft[],
): string[] {
  return drafts
    .map(buildQueryString)
    .filter((value): value is string => Boolean(value))
}

/** Query methods that nest other query objects in `values` (not leaf filters). */
const COMPOUND_CONDITION_METHODS = new Set(['and', 'or'])

/**
 * Coerce a condition value for display without calling `String(object)`.
 * Appwrite's SDK parses API JSON with json-bigint, which yields null-prototype
 * objects; `String(nullProtoObject)` throws "Cannot convert object to primitive value".
 */
function coerceConditionValue(value: unknown): string {
  if (value == null) return ''
  switch (typeof value) {
    case 'string':
      return value
    case 'number':
    case 'boolean':
    case 'bigint':
      return String(value)
    case 'object':
      try {
        return JSON.stringify(value)
      } catch {
        return ''
      }
    default:
      return ''
  }
}

function coerceConditionValues(valuesRaw: unknown): string[] {
  if (Array.isArray(valuesRaw)) {
    return valuesRaw
      .map(coerceConditionValue)
      .filter((value) => value.length > 0)
  }
  if (valuesRaw == null) return []
  const value = coerceConditionValue(valuesRaw)
  return value ? [value] : []
}

function readConditionRecord(item: object): {
  method: string
  attribute: string
  valuesRaw: unknown
} {
  const record = item as Record<string, unknown>
  const method = coerceConditionValue(
    record.method ?? record.operator ?? 'equal',
  )
  const attribute = coerceConditionValue(
    record.attribute ?? record.field ?? record.key ?? '',
  )
  return {
    method: method || 'equal',
    attribute: attribute || 'condition',
    valuesRaw: record.values ?? record.value,
  }
}

/**
 * Parse one condition entry into leaf conditions.
 * Compound `and` / `or` queries are expanded so nested query objects are never
 * passed through `String()` (which throws on json-bigint null-prototype objects).
 */
function parseConditionItem(item: unknown): ParsedFirewallCondition[] {
  if (typeof item === 'string') {
    try {
      const parsed = JSON.parse(item) as unknown
      if (parsed && typeof parsed === 'object') {
        return parseConditionItem(parsed)
      }
      return [
        {
          attribute: 'condition',
          operator: 'equal',
          values: [item],
        },
      ]
    } catch {
      return [
        {
          attribute: 'condition',
          operator: 'equal',
          values: [item],
        },
      ]
    }
  }

  if (!item || typeof item !== 'object') return []

  const { method, attribute, valuesRaw } = readConditionRecord(item)

  if (COMPOUND_CONDITION_METHODS.has(method)) {
    const nested = Array.isArray(valuesRaw) ? valuesRaw : []
    return nested.flatMap(parseConditionItem)
  }

  return [
    {
      attribute,
      operator: method,
      values: coerceConditionValues(valuesRaw),
    },
  ]
}

export function parseFirewallConditions(
  conditions: unknown,
): ParsedFirewallCondition[] {
  const rawList: unknown[] = Array.isArray(conditions)
    ? conditions
    : typeof conditions === 'string'
      ? (() => {
          try {
            const parsed = JSON.parse(conditions)
            return Array.isArray(parsed) ? parsed : [conditions]
          } catch {
            return [conditions]
          }
        })()
      : conditions && typeof conditions === 'object'
        ? Object.values(conditions as Record<string, unknown>)
        : []

  return rawList.flatMap(parseConditionItem)
}

export function draftsFromParsedConditions(
  parsed: ParsedFirewallCondition[],
): FirewallConditionDraft[] {
  if (parsed.length === 0) return [createEmptyConditionDraft()]

  return parsed.map((item) => {
    // Prefixed attributes (headers.x-custom / query.token) split into a
    // dynamic-key attribute + key.
    const dynamic = splitDynamicAttribute(item.attribute)

    const attribute =
      dynamic?.attribute ??
      ((FIREWALL_CONDITION_ATTRIBUTES.some((a) => a.value === item.attribute)
        ? item.attribute
        : 'ip') as FirewallConditionAttribute)

    const operator = (
      FIREWALL_CONDITION_OPERATORS.some((o) => o.value === item.operator) &&
      isOperatorAllowedForAttribute(
        attribute,
        item.operator as FirewallConditionOperator,
      )
        ? item.operator
        : defaultOperatorForAttribute(attribute)
    ) as FirewallConditionOperator

    // Several values load one per line when the operator reads them all.
    const kept = acceptsMultipleValues(operator)
      ? item.values
      : item.values.slice(0, 1)
    const value = kept
      .map((v) =>
        UPPERCASE_VALUE_ATTRIBUTES.has(attribute) ? v.toUpperCase() : v,
      )
      .join('\n')

    return {
      id: `cond_${Math.random().toString(36).slice(2, 10)}`,
      attribute,
      operator,
      value,
      key: dynamic?.key,
    }
  })
}

/** Split an API attribute like `headers.x-custom` into attribute + key. */
function splitDynamicAttribute(
  attribute: string,
): { attribute: FirewallDynamicKeyAttribute; key: string } | null {
  for (const [dynamicAttribute, prefix] of Object.entries(
    DYNAMIC_KEY_PREFIXES,
  ) as Array<[FirewallDynamicKeyAttribute, string]>) {
    if (attribute.startsWith(prefix) && attribute.length > prefix.length) {
      return {
        attribute: dynamicAttribute,
        key: attribute.slice(prefix.length),
      }
    }
  }
  return null
}

export function formatConditionSummary(
  condition: ParsedFirewallCondition,
): string {
  const dynamic = splitDynamicAttribute(condition.attribute)
  const attr = dynamic
    ? `${
        FIREWALL_CONDITION_ATTRIBUTES.find((a) => a.value === dynamic.attribute)
          ?.label ?? dynamic.attribute
      } "${dynamic.key}"`
    : (FIREWALL_CONDITION_ATTRIBUTES.find(
        (a) => a.value === condition.attribute,
      )?.label ?? condition.attribute)
  const op =
    FIREWALL_CONDITION_OPERATORS.find((o) => o.value === condition.operator)
      ?.label ?? condition.operator
  const value = condition.values.join(', ')
  return value ? `${attr} ${op} ${value}` : `${attr} ${op}`
}

type ComparableCondition = {
  method: unknown
  attribute: unknown
  values: unknown
}

/** Leaf conditions with `and` groups unwrapped, in a shape that compares as JSON. */
function flattenAndGroups(item: unknown): ComparableCondition[] {
  let condition = item
  if (typeof condition === 'string') {
    try {
      condition = JSON.parse(condition) as unknown
    } catch {
      return [{ method: null, attribute: null, values: condition }]
    }
  }
  if (!condition || typeof condition !== 'object') {
    return [{ method: null, attribute: null, values: condition }]
  }
  const record = condition as Record<string, unknown>
  if (record.method === 'and' && Array.isArray(record.values)) {
    return record.values.flatMap(flattenAndGroups)
  }
  return [
    {
      method: record.method ?? null,
      attribute: record.attribute ?? null,
      values: record.values ?? [],
    },
  ]
}

/**
 * True when the conditions builder can show these stored conditions and save
 * them back unchanged. Top-level conditions and `and` groups must all match, so
 * they flatten safely. An `or` group, several values on an operator that reads
 * only the first, or an attribute or operator the builder lacks would be
 * rewritten by a save.
 */
export function fitsConditionsBuilder(conditions: unknown): boolean {
  if (!Array.isArray(conditions)) return false
  const stored = conditions.flatMap(flattenAndGroups)
  const saved = serializeFirewallConditions(
    draftsFromParsedConditions(parseFirewallConditions(conditions)),
  ).flatMap(flattenAndGroups)
  return JSON.stringify(stored) === JSON.stringify(saved)
}
