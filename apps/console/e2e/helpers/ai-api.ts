import type { Page, Route } from '@playwright/test'

/**
 * The Appwrite API of a project with the AI service, mocked at the network
 * layer for the AI specs: generations, providers and
 * their models, the AI data policy, and the few Console calls a project page
 * makes. State lives in the returned object, so a spec can seed it before the
 * page loads and read back what the Console sent.
 */

export const NOW = '2026-12-16T12:00:00.000+00:00'

/**
 * What each AI usage metric adds up to in the last hour. Cached input tokens
 * are part of the input: 40% of it.
 */
const USAGE_TOTALS: Record<string, number> = {
  // In billionths of a dollar: $1.284.
  'ai.cost': 1_284_000_000,
  'ai.requests': 57,
  'ai.tokens.input': 18_400,
  'ai.tokens.input.cached': 7_360,
  'ai.tokens.output': 4_600,
}

/** What each model adds up to. A project's own provider has no cost. */
const USAGE_BY_MODEL: Record<string, Record<string, number>> = {
  'ai.requests': {
    'openai/gpt-6.1-terra': 24,
    'appwrite/gpt-5.2': 21,
    'appwrite/gpt-image-2': 12,
  },
  'ai.cost': {
    'appwrite/gpt-image-2': 1_020_000_000,
    'appwrite/gpt-5.2': 264_000_000,
  },
}

/** The signed-in account every state starts from. A state holds its own copy. */
export const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Demo Operator',
  registration: NOW,
  status: true,
  labels: [],
  passwordUpdate: NOW,
  email: 'demo@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  prefs: {} as Record<string, unknown>,
  targets: [],
  accessedAt: NOW,
}

/**
 * Announcements the account has closed. They run on dates of their own and
 * open over the page (the Terraform card covers a list's toolbar for a week),
 * so without this a spec would pass or fail by the calendar.
 */
const DISMISSED_BANNERS = ['terraform-promo-2026-12']

const accountPrefs = (): Record<string, unknown> => ({
  'console.dismissedBanners': DISMISSED_BANNERS.join(','),
})

export const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Almost Apps',
  billingPlan: 'official-tier-1',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
}

/** A Core plan: it has the AI service and keeps logs for seven days. */
export const PLAN = {
  $id: ORGANIZATION.billingPlan,
  name: 'Core',
  usageLogs: 30,
  activityLogs: 7,
  supportsAI: true,
}

export const PROJECT = {
  $id: 'deskpass',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Deskpass',
  teamId: ORGANIZATION.$id,
  region: 'fra',
  status: 'active',
  // Already reached by an SDK, so the activation bar stays out of the way.
  pingCount: 1,
  firstAccessedAt: NOW,
}

const SCOPES = [
  'projects.read',
  'projects.write',
  'billing.read',
  'usage.read',
  'keys.read',
  'keys.write',
  'buckets.read',
  'buckets.write',
  'files.read',
  'files.write',
  'functions.read',
  'functions.write',
  'sites.read',
  'sites.write',
  'ai.generations.read',
  'ai.generations.write',
  'ai.guardrails.read',
  'ai.guardrails.write',
  'ai.providers.read',
  'ai.providers.write',
  'project.policies.read',
  'project.policies.write',
]

type Json = Record<string, unknown>

export type MockGeneration = Json & {
  $id: string
  type: 'text' | 'image' | 'speech' | 'video'
  model: string
  status: string
}

export type MockProvider = Json & {
  $id: string
  name: string
  provider: string
  enabled: boolean
  models: string[]
  retention: boolean
  training: boolean
  region: string | null
}

export type MockModel = Json & { $id: string }

export type MockGuardrail = Json & { $id: string; type: string }

/** An API key, a function or a site: what can have guardrails. */
export type MockResource = Json & { $id: string; guardrailIds: string[] }

const minutesAgo = (minutes: number) =>
  new Date(Date.parse(NOW) - minutes * 60_000).toISOString()

const TEXT_PARAMETERS = [
  'messages',
  'maxOutputTokens',
  'temperature',
  'topP',
  'stop',
  'reasoningEffort',
  'schema',
  'format',
  'tools',
  'toolChoice',
  'seed',
  'maxRepairs',
]

const model = ($id: string, extra: Json = {}): MockModel => ({
  $id,
  providerId: 'appwrite',
  types: ['text'],
  contextTokens: 400_000,
  maxOutputTokens: 128_000,
  supportedParameters: TEXT_PARAMETERS,
  retention: true,
  training: false,
  region: 'us',
  ...extra,
})

/** A model of one media type: it has no limits or parameters, which are text's. */
const mediaModel = (
  $id: string,
  type: 'image' | 'speech' | 'video',
): MockModel =>
  model($id, {
    types: [type],
    contextTokens: null,
    maxOutputTokens: null,
    supportedParameters: [],
  })

const ownModel = (providerId: string, $id: string, extra: Json = {}) =>
  model($id, {
    providerId,
    supportedParameters: ['messages', 'maxOutputTokens'],
    ...extra,
  })

export const provider = (
  $id: string,
  name: string,
  type: string,
  extra: Partial<MockProvider> = {},
): MockProvider => ({
  $id,
  $createdAt: minutesAgo(60 * 24 * 9),
  $updatedAt: minutesAgo(90),
  name,
  provider: type,
  enabled: true,
  models: [],
  endpoint: '',
  retention: true,
  training: true,
  region: null,
  hint: '',
  ...extra,
})

export const guardrail = (
  $id: string,
  name: string,
  type: string,
  action: string,
  extra: Json = {},
): MockGuardrail => ({
  $id,
  $createdAt: minutesAgo(60 * 24 * 2),
  $updatedAt: minutesAgo(60 * 24),
  name,
  type,
  action,
  targets: ['input'],
  personalDataTypes: [],
  regexPatterns: [],
  wordsList: [],
  ...extra,
})

const base = (
  $id: string,
  minutes: number,
  type: MockGeneration['type'],
  modelName: string,
  extra: Json = {},
): MockGeneration => ({
  $id,
  $createdAt: minutesAgo(minutes),
  $updatedAt: minutesAgo(minutes),
  type,
  model: modelName,
  status: 'completed',
  error: '',
  async: false,
  duration: 1.42,
  // Known for the models Appwrite offers only.
  cost: modelName.startsWith('appwrite/') ? 0.000412 : null,
  apiKeyId: 'key-backend',
  guardrailIds: [],
  ...extra,
})

const text = (
  $id: string,
  minutes: number,
  modelName: string,
  extra: Json = {},
): MockGeneration =>
  base($id, minutes, 'text', modelName, {
    content: '',
    reasoning: '',
    json: null,
    toolCalls: [],
    logprobs: [],
    finishReason: 'stop',
    repairs: 0,
    repairStatus: null,
    streamed: false,
    timeToFirstToken: 0.31,
    inputTokens: 1240,
    outputTokens: 338,
    cacheReadTokens: 0,
    cacheWriteTokens: 0,
    reasoningTokens: 0,
    ...extra,
  })

/** One generation of each kind and outcome the list and the drawer show. */
export function sampleGenerations(): MockGeneration[] {
  return [
    base('gen-video-processing', 3, 'video', 'appwrite/sora-2', {
      status: 'processing',
      async: true,
      duration: 0,
      cost: null,
      bucketId: 'generated',
      fileId: '',
      seconds: 8,
      resolution: '720p',
      aspectRatio: '16:9',
      outputDuration: null,
    }),
    text('gen-text-streamed', 7, 'appwrite/gpt-5.2', {
      streamed: true,
      apiKeyId: '',
    }),
    text('gen-text-async', 12, 'openai/gpt-6.1-terra', {
      async: true,
      duration: 3.8,
      content:
        'The customer cannot sign in after changing their email address. The reset link goes to the old address.',
      reasoning: 'The key facts are the email change and the reset link.',
      json: { category: 'account-access', priority: 'high' },
      repairStatus: 'repaired',
      toolCalls: [
        {
          id: 'call_8f2c',
          name: 'lookupUser',
          arguments: { email: 'walter@deskpass.dev' },
        },
      ],
      reasoningTokens: 96,
      cacheReadTokens: 744,
      // One of them was deleted since.
      guardrailIds: ['customer-data', 'old-words'],
    }),
    base('gen-image', 25, 'image', 'appwrite/gpt-image-2', {
      duration: 9.6,
      cost: 0.0381,
      bucketId: 'generated',
      fileId: 'file-paper-plane',
      size: '1024x1024',
      quality: 'medium',
      inputTokens: 18,
      outputTokens: 1056,
    }),
    base('gen-speech', 41, 'speech', 'appwrite/gpt-4o-mini-tts', {
      duration: 1.9,
      bucketId: 'generated',
      fileId: 'file-welcome-audio',
      voice: 'coral',
      format: 'mp3',
      speed: null,
      inputTokens: null,
      outputTokens: null,
      inputCharacters: 420,
      outputDuration: 28.4,
    }),
    text('gen-text-failed', 58, 'anthropic/claude-sonnet-5-5', {
      status: 'failed',
      error: 'ai_provider_rate_limited',
      duration: 0.4,
      finishReason: null,
      timeToFirstToken: null,
      inputTokens: null,
      outputTokens: null,
      cacheReadTokens: null,
      cacheWriteTokens: null,
      reasoningTokens: null,
    }),
    text('gen-text-canceled', 75, 'appwrite/gpt-5.2-mini', {
      status: 'canceled',
      error: 'ai_generation_canceled',
      streamed: true,
      duration: 2.2,
    }),
    base('gen-video', 130, 'video', 'appwrite/sora-2', {
      async: true,
      duration: 74,
      cost: 1.2,
      bucketId: 'generated',
      fileId: 'file-launch-clip',
      seconds: 8,
      resolution: '1080p',
      aspectRatio: '16:9',
      outputDuration: 8,
    }),
  ]
}

/** `appwrite` and one provider of each kind of state the list shows. */
export function sampleProviders(): MockProvider[] {
  return [
    provider('appwrite', 'Appwrite', 'appwrite'),
    provider('openai', 'OpenAI production', 'openai', {
      models: ['gpt-6.1-terra', 'gpt-6.1-sol'],
      training: false,
      region: 'us',
      hint: 'sk-pro…9f2c',
    }),
    provider('anthropic', 'Anthropic', 'anthropic', {
      retention: false,
      training: false,
      region: 'us',
      hint: 'sk-ant…f3a9',
    }),
    provider('openrouter', 'OpenRouter', 'openrouter', {
      enabled: false,
      hint: 'sk-or-…77b1',
    }),
    provider('eu-cluster', 'EU inference cluster', 'custom', {
      endpoint: 'https://llm.deskpass.dev/v1',
      retention: false,
      training: false,
      region: 'eu',
      hint: 'dp-liv…0c4e',
    }),
  ]
}

/** One guardrail of each type. */
export function sampleGuardrails(): MockGuardrail[] {
  return [
    guardrail('no-secrets', 'No secrets', 'secrets', 'block'),
    guardrail('customer-data', 'Customer data', 'personalData', 'redact', {
      personalDataTypes: ['email', 'phone', 'creditCard'],
    }),
    guardrail('order-numbers', 'Order numbers', 'regex', 'redact', {
      targets: ['input', 'output'],
      regexPatterns: ['ORD-[0-9]{8}'],
    }),
    guardrail('competitors', 'Competitor names', 'words', 'flag', {
      targets: ['output'],
      wordsList: ['Globex', 'Initech', 'Umbrella Cloud'],
    }),
  ]
}

export function sampleKeys(): MockResource[] {
  return [
    {
      $id: 'key-backend',
      $createdAt: minutesAgo(60 * 24 * 5),
      $updatedAt: minutesAgo(60 * 24 * 5),
      name: 'Backend',
      expire: '',
      scopes: ['ai.generations.write'],
      secret: 'standard_2f9c1b7d40e84c1c9a5b',
      accessedAt: '',
      sdks: [],
      guardrailIds: ['no-secrets', 'customer-data'],
    },
  ]
}

/** What a function and a site share. */
const deployable = ($id: string, name: string, extra: Json): MockResource => ({
  $id,
  $createdAt: minutesAgo(60 * 24 * 5),
  $updatedAt: minutesAgo(60 * 24 * 5),
  name,
  description: '',
  enabled: true,
  live: true,
  logging: true,
  deploymentRetention: 0,
  deploymentId: '',
  deploymentCreatedAt: '',
  latestDeploymentId: '',
  latestDeploymentCreatedAt: '',
  latestDeploymentStatus: '',
  scopes: ['ai.generations.write'],
  vars: [],
  timeout: 15,
  installationId: '',
  providerRepositoryId: '',
  providerBranch: '',
  providerRootDirectory: '',
  providerSilentMode: false,
  providerBranches: [],
  providerPaths: [],
  buildSpecification: 's-1vcpu-512mb',
  runtimeSpecification: 's-1vcpu-512mb',
  guardrailIds: [],
  ...extra,
})

export const sampleFunctions = (): MockResource[] => [
  deployable('support-bot', 'Support bot', {
    execute: ['any'],
    runtime: 'node-22',
    events: [],
    schedule: '',
    interval: 0,
    entrypoint: 'src/main.js',
    commands: 'npm install',
    framework: '',
    version: 'v5',
    emailEnabled: false,
    guardrailIds: ['no-secrets'],
  }),
]

export const sampleSites = (): MockResource[] => [
  deployable('help-center', 'Help center', {
    framework: 'nextjs',
    installCommand: 'npm install',
    buildCommand: 'npm run build',
    startCommand: '',
    outputDirectory: './.next',
    buildRuntime: 'node-22',
    adapter: 'ssr',
    fallbackFile: '',
    analyticsEnabled: false,
    analyticsPropertyId: '',
  }),
]

/** What each provider lists. A new provider gets `MODELS.default`. */
export function sampleModels(): Record<string, MockModel[]> {
  return {
    appwrite: [
      model('gpt-5.2'),
      model('gpt-5.2-mini'),
      model('ergo-1.0', {
        contextTokens: 128_000,
        maxOutputTokens: 16_000,
        retention: false,
        region: 'eu',
      }),
      mediaModel('gpt-image-2', 'image'),
      mediaModel('gpt-4o-mini-tts', 'speech'),
      mediaModel('sora-2', 'video'),
    ],
    openai: [
      ownModel('openai', 'gpt-6.1-terra', { training: false }),
      ownModel('openai', 'gpt-6.1-sol', { training: false }),
    ],
    anthropic: [
      ownModel('anthropic', 'claude-sonnet-5-5', {
        contextTokens: 500_000,
        maxOutputTokens: 64_000,
        retention: false,
      }),
      ownModel('anthropic', 'claude-haiku-5-5', {
        contextTokens: 200_000,
        maxOutputTokens: 32_000,
        retention: false,
      }),
    ],
    'eu-cluster': [
      ownModel('eu-cluster', 'llama3.3-70b-instruct', {
        contextTokens: null,
        maxOutputTokens: null,
        retention: false,
        region: 'eu',
      }),
    ],
    default: [
      ownModel('default', 'gpt-6.1-terra'),
      ownModel('default', 'gpt-6.1-sol'),
      ownModel('default', 'gpt-6-luna'),
    ],
  }
}

export type MockAccount = Omit<typeof ACCOUNT, 'prefs'> & {
  prefs: Record<string, unknown>
}

export type AIState = {
  /** The signed-in account. `PATCH /account/prefs` replaces its prefs. */
  account: MockAccount
  plan: Json
  /** The plan request fails, as an API that is down. */
  planFails: boolean
  scopes: string[]
  generations: MockGeneration[]
  providers: MockProvider[]
  models: Record<string, MockModel[]>
  /** Total `listModels` reports for a provider, when it differs from its list (5000 = more than the server counts). */
  modelTotals: Record<string, number>
  policy: { retention: boolean; regions: string[]; training: boolean }
  guardrails: MockGuardrail[]
  keys: MockResource[]
  functions: MockResource[]
  sites: MockResource[]
  buckets: Json[]
  /** A provider API key containing this text is refused on create and update. */
  invalidKey: string
  /**
   * Providers whose `listModels` fails with a rejected key, until their key is
   * replaced. Seed the ID a spec is about to create to fail its first test.
   */
  brokenProviders: Set<string>
  /** Requests the Console sent, newest last: method, API path and JSON body. */
  requests: { method: string; path: string; body: Json | null; url: URL }[]
  /** Text the stream route writes, a few characters per event. */
  streamAnswer: string
  /**
   * How the stream ends: with its generation, with an `error` event after the
   * text, or never, as a model that has not written anything yet.
   */
  streamEnd: 'generation' | 'error' | 'pending'
  /**
   * Calls no mock answered, as `METHOD /path`. The Console asks for more than
   * this mock knows on every project page, so read `unansweredProductCalls`.
   */
  unhandled: string[]
}

/**
 * The calls to the AI service, and to the AI data policy, that no mock
 * answered. A spec asserts it stays empty: the Console then asked the product
 * for nothing this mock does not know.
 */
export function unansweredProductCalls(state: AIState): string[] {
  return state.unhandled.filter((call) =>
    /^\S+ \/(ai|project\/policies)(\/|$)/.test(call),
  )
}

export function createAIState(overrides: Partial<AIState> = {}): AIState {
  return {
    account: { ...ACCOUNT, prefs: accountPrefs() },
    plan: { ...PLAN },
    planFails: false,
    scopes: [...SCOPES],
    generations: sampleGenerations(),
    providers: sampleProviders(),
    models: sampleModels(),
    modelTotals: {},
    policy: { retention: true, regions: [], training: true },
    guardrails: sampleGuardrails(),
    keys: sampleKeys(),
    functions: sampleFunctions(),
    sites: sampleSites(),
    buckets: [
      {
        $id: 'generated',
        $createdAt: NOW,
        $updatedAt: NOW,
        $permissions: [],
        name: 'Generated media',
        enabled: true,
        fileSecurity: false,
        maximumFileSize: 30_000_000,
        allowedFileExtensions: [],
        compression: 'none',
        encryption: true,
        antivirus: true,
        transformations: true,
      },
    ],
    invalidKey: 'bad',
    brokenProviders: new Set(),
    requests: [],
    streamAnswer:
      "Welcome aboard! Add your first task and let's get things done together.",
    streamEnd: 'generation',
    unhandled: [],
    ...overrides,
  }
}

type Query = { method: string; attribute?: string; values?: unknown[] }

/** The list queries of a request, as the SDK encodes them in its URL. */
export function queriesOf(url: URL): Query[] {
  return [...url.searchParams]
    .filter(([key]) => key === 'queries' || key.startsWith('queries['))
    .map(([, query]) => JSON.parse(query) as Query)
}

/** The requests the Console sent with a method to an API path, oldest first. */
export function requestsSent(
  state: AIState,
  method: string,
  path: string | RegExp,
): AIState['requests'] {
  return state.requests.filter(
    (request) =>
      request.method === method &&
      (typeof path === 'string'
        ? request.path === path
        : path.test(request.path)),
  )
}

/** Applies the filters, order, offset and limit of list queries. */
function applyQueries<T extends Json>(rows: T[], url: URL) {
  const all = queriesOf(url)
  let found = rows.filter((row) =>
    all.every((query) => {
      const value = query.attribute ? row[query.attribute] : undefined
      const values = query.values ?? []
      switch (query.method) {
        case 'equal':
          return values.includes(value)
        case 'notEqual':
          return !values.includes(value)
        case 'startsWith':
          return String(value ?? '').startsWith(String(values[0]))
        case 'contains':
          return values.some((item) =>
            Array.isArray(value)
              ? value.includes(item)
              : String(value ?? '').includes(String(item)),
          )
        case 'isNull':
          return value == null
        case 'isNotNull':
          return value != null
        default:
          return true
      }
    }),
  )
  const total = found.length
  const order = all.find(
    (query) => query.method === 'orderAsc' || query.method === 'orderDesc',
  )
  if (order?.attribute) {
    const key = order.attribute
    found = [...found].sort((a, b) =>
      String(a[key] ?? '').localeCompare(String(b[key] ?? '')),
    )
    if (order.method === 'orderDesc') found.reverse()
  }
  const offset = Number(
    all.find((query) => query.method === 'offset')?.values?.[0] ?? 0,
  )
  const limit = Number(
    all.find((query) => query.method === 'limit')?.values?.[0] ?? 25,
  )
  return { rows: found.slice(offset, offset + limit), total }
}

function corsHeaders(route: Route): Record<string, string> {
  return {
    'access-control-allow-origin': route.request().headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': '*',
  }
}

const error = (code: number, type: string, message: string) => ({
  message,
  code,
  type,
  version: '1.0',
})

/** A transparent 1x1 PNG. */
const PIXEL = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
  'base64',
)

const hint = (key: string) =>
  key.length <= 12 ? `…${key.slice(-2)}` : `${key.slice(0, 6)}…${key.slice(-4)}`

/** Every `/v1` call, on any region host, is answered here; the app itself is served live. */
export async function mockAIApi(
  page: Page,
  baseURL: string,
  state: AIState = createAIState(),
  features: Record<string, boolean> = { ai: true },
): Promise<AIState> {
  const localOrigin = new URL(baseURL).origin

  // The product is still behind its feature flag.
  await page.addInitScript((flags) => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: flags }),
    )
  }, features)

  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const apiPath = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === localOrigin && !apiPath) return route.continue()

    const headers = corsHeaders(route)
    const method = request.method()
    if (!apiPath || method === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })
    // As the API answers a delete: no body, and no JSON for the SDK to parse.
    const noContent = () => route.fulfill({ status: 204, headers })
    let body: Json | null = null
    try {
      body = request.postDataJSON() as Json | null
    } catch {
      body = null
    }
    state.requests.push({ method, path: apiPath, body, url })

    // ---- Console and project scaffolding ----
    if (apiPath === '/account') return json(200, state.account)
    if (apiPath === '/account/prefs') {
      if (method !== 'PATCH') return json(200, state.account.prefs)
      state.account = {
        ...state.account,
        prefs: (body?.prefs as Record<string, unknown>) ?? {},
      }
      return json(200, state.account)
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/health/version') return json(200, { version: '1.8.0' })
    if (apiPath === '/locale')
      return json(200, { countryCode: 'DE', country: 'Germany', eu: true })
    if (apiPath === '/locale/codes')
      return json(200, { total: 0, localeCodes: [] })
    if (apiPath === '/console/variables') return json(200, {})
    if (apiPath === '/console/scopes/project')
      return json(200, {
        total: 1,
        scopes: [
          {
            $id: 'ai.generations.write',
            description: 'Access to create and delete AI generations',
            category: 'AI',
            deprecated: false,
          },
        ],
      })
    if (apiPath === `/organizations/${ORGANIZATION.$id}/roles`)
      return json(200, { roles: ['owner'], scopes: state.scopes })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath === `/organizations/${ORGANIZATION.$id}/plan`) {
      if (state.planFails)
        return json(503, error(503, 'general_unknown', 'Service unavailable'))
      return json(200, state.plan)
    }
    if (apiPath.endsWith('/memberships'))
      return json(200, { total: 0, memberships: [] })
    if (apiPath === '/projects' || apiPath === '/organization/projects')
      return json(200, { total: 1, projects: [PROJECT] })
    if (
      apiPath === '/project' ||
      apiPath === `/projects/${PROJECT.$id}` ||
      apiPath === `/projects/${PROJECT.$id}/console-access`
    )
      return json(200, PROJECT)
    if (apiPath === '/usage/events') {
      const metrics = [...url.searchParams]
        .filter(([key]) => key === 'metrics' || key.startsWith('metrics['))
        .map(([, value]) => value)
      const byModel = [...url.searchParams].some(
        ([key, value]) =>
          key.startsWith('dimensions') && value === 'resourceId',
      )
      return json(200, {
        interval: '1h',
        metrics: metrics.map((metric) => ({
          metric,
          points:
            byModel && USAGE_BY_MODEL[metric]
              ? Object.entries(USAGE_BY_MODEL[metric]).map(
                  ([resourceId, value]) => ({
                    resourceId,
                    resourceType: 'aiModels',
                    value,
                  }),
                )
              : [
                  {
                    // An hour ago, so a chart of the last 24 hours has it.
                    time: new Date(Date.now() - 3_600_000).toISOString(),
                    value: USAGE_TOTALS[metric] ?? 18_400,
                  },
                ],
        })),
      })
    }
    if (apiPath === '/usage/gauges')
      return json(200, { interval: '1h', metrics: [] })
    if (apiPath === '/storage/buckets')
      return json(200, { total: state.buckets.length, buckets: state.buckets })
    // The file a media generation saved, and a pixel wherever it is previewed.
    const file = apiPath.match(
      /^\/storage\/buckets\/([^/]+)\/files\/([^/]+)(\/(?:preview|view|download))?$/,
    )
    if (file && method === 'GET') {
      if (file[3]) {
        return route.fulfill({
          status: 200,
          headers: { ...headers, 'content-type': 'image/png' },
          body: PIXEL,
        })
      }
      const savedBy = state.generations.find(
        (item) => item.fileId === file[2],
      )?.type
      const [extension, mimeType] =
        savedBy === 'speech'
          ? ['mp3', 'audio/mpeg']
          : savedBy === 'video'
            ? ['mp4', 'video/mp4']
            : ['png', 'image/png']
      return json(200, {
        $id: file[2],
        bucketId: file[1],
        $createdAt: NOW,
        $updatedAt: NOW,
        $permissions: [],
        name: `${file[2]}.${extension}`,
        signature: 'd41d8cd98f00b204e9800998ecf8427e',
        mimeType,
        sizeOriginal: 68,
        chunksTotal: 1,
        chunksUploaded: 1,
      })
    }

    // ---- AI data policy ----
    if (apiPath === '/project/policies/ai-data') {
      if (method === 'PATCH') Object.assign(state.policy, body ?? {})
      return json(200, { $id: 'ai-data', ...state.policy })
    }

    // ---- API keys, functions and sites ----
    // What the settings of a function and a site read besides it: nothing of it is set up.
    const emptyList = apiPath.match(
      /^\/(?:project|functions|sites|vcs|proxy)(?:\/[^/]+)?\/(variables|runtimes|frameworks|specifications|installations|deployments|rules)$/,
    )?.[1]
    if (emptyList && method === 'GET')
      return json(200, { total: 0, [emptyList]: [] })
    const resources = apiPath.match(/^\/(?:project\/)?(keys|functions|sites)$/)
    if (resources && method === 'GET') {
      const kind = resources[1] as 'keys' | 'functions' | 'sites'
      const { rows, total } = applyQueries(state[kind], url)
      return json(200, { total, [kind]: rows })
    }
    if (apiPath === '/project/keys' && method === 'POST') {
      const key = {
        ...sampleKeys()[0],
        guardrailIds: [],
        ...body,
        $id: 'key-new',
      } as MockResource
      state.keys.push(key)
      return json(201, key)
    }
    const resource = apiPath.match(
      /^\/(project\/keys|functions|sites)\/([^/]+)$/,
    )
    if (resource) {
      const found = (
        resource[1] === 'project/keys'
          ? state.keys
          : resource[1] === 'functions'
            ? state.functions
            : state.sites
      ).find((item) => item.$id === decodeURIComponent(resource[2]))
      if (found) {
        // What isn't sent is left as it is.
        if (method === 'PUT') Object.assign(found, body, { $updatedAt: NOW })
        return json(200, found)
      }
    }

    // ---- AI guardrails ----
    if (apiPath === '/ai/guardrails' && method === 'GET') {
      const { rows, total } = applyQueries(state.guardrails, url)
      return json(200, { total, guardrails: rows })
    }
    const guardrailWrite = apiPath.match(
      /^\/ai\/guardrails\/(secrets|personal-data|regex|words)(?:\/([^/]+))?$/,
    )
    if (guardrailWrite && (method === 'POST' || method === 'PATCH')) {
      const type =
        guardrailWrite[1] === 'personal-data'
          ? 'personalData'
          : guardrailWrite[1]
      if ((body?.regexPatterns as string[] | undefined)?.includes('(')) {
        return json(
          400,
          error(
            400,
            'general_argument_invalid',
            'regexPatterns 0: pattern is not a valid regular expression: missing closing parenthesis at offset 1.',
          ),
        )
      }
      if (method === 'POST') {
        const { guardrailId, name, action, ...extra } = body ?? {}
        const next = guardrail(
          String(guardrailId),
          String(name),
          type,
          String(action),
          extra,
        )
        state.guardrails.push(next)
        return json(201, next)
      }
      const current = state.guardrails.find(
        (item) => item.$id === guardrailWrite[2],
      )
      if (current) {
        Object.assign(current, body, { $updatedAt: NOW })
        return json(200, current)
      }
    }
    const guardrailId = apiPath.match(/^\/ai\/guardrails\/([^/]+)$/)?.[1]
    if (guardrailId && method === 'DELETE') {
      const others = (item: string) => item !== guardrailId
      state.guardrails = state.guardrails.filter((item) => others(item.$id))
      for (const item of [...state.keys, ...state.functions, ...state.sites]) {
        item.guardrailIds = item.guardrailIds.filter(others)
      }
      return noContent()
    }

    // ---- AI generations ----
    if (apiPath === '/ai/generations' && method === 'GET') {
      const { rows, total } = applyQueries(state.generations, url)
      return json(200, { total, generations: rows })
    }
    if (apiPath === '/ai/generations/text/stream') {
      if (state.streamEnd === 'pending') return
      const generation = text(
        `gen-stream-${state.generations.length}`,
        0,
        String(body?.model),
        { streamed: true, apiKeyId: '', content: state.streamAnswer },
      )
      state.generations.unshift({ ...generation, content: '' })
      const chunks = state.streamAnswer.match(/.{1,12}/gs) ?? []
      const events = [
        ...chunks.map(
          (content) => `event: delta\ndata: ${JSON.stringify({ content })}\n\n`,
        ),
        ': ping\n\n',
        state.streamEnd === 'error'
          ? `event: error\ndata: ${JSON.stringify(
              error(
                502,
                'ai_provider_unavailable',
                'The provider stopped answering.',
              ),
            )}\n\n`
          : `event: generation\ndata: ${JSON.stringify(generation)}\n\n`,
      ]
      return route.fulfill({
        status: 200,
        headers: { ...headers, 'content-type': 'text/event-stream' },
        body: events.join(''),
      })
    }
    const created = apiPath.match(
      /^\/ai\/generations\/(text|image|speech|video)$/,
    )
    if (created && method === 'POST') {
      const type = created[1] as MockGeneration['type']
      const modelName = String(body?.model)
      const [providerId] = modelName.split('/')
      const owner = state.providers.find((item) => item.$id === providerId)
      if (!owner) {
        return json(
          404,
          error(
            404,
            'ai_provider_not_found',
            'AI provider with the requested ID could not be found.',
          ),
        )
      }
      const background = type === 'video' || body?.async === true
      const $id = `gen-new-${state.generations.length}`
      const generation =
        type === 'text'
          ? text($id, 0, modelName, {
              apiKeyId: '',
              async: background,
              content: background ? '' : state.streamAnswer,
              json: body?.schema ? { title: 'Welcome aboard' } : null,
              repairStatus: body?.schema ? 'notNeeded' : null,
            })
          : base($id, 0, type, modelName, {
              apiKeyId: '',
              async: background,
              bucketId: body?.bucketId,
              fileId: background ? '' : `file-${$id}`,
              size: body?.size ?? null,
              quality: body?.quality ?? null,
              voice: body?.voice ?? '',
              format: body?.format ?? 'mp3',
              speed: body?.speed ?? null,
              seconds: body?.seconds ?? null,
              resolution: body?.resolution ?? null,
              aspectRatio: body?.aspectRatio ?? null,
              inputTokens: type === 'image' ? 18 : null,
              outputTokens: type === 'image' ? 1056 : null,
              inputCharacters: type === 'speech' ? 71 : null,
              outputDuration: type === 'speech' ? 4.7 : null,
            })
      if (background) Object.assign(generation, { status: 'processing' })
      // Read later, only an async text generation keeps its answer.
      state.generations.unshift(
        type === 'text' && !background
          ? { ...generation, content: '' }
          : generation,
      )
      return json(background ? 202 : type === 'text' ? 200 : 201, generation)
    }
    const generationId = apiPath.match(/^\/ai\/generations\/([^/]+)$/)?.[1]
    if (generationId) {
      const index = state.generations.findIndex(
        (item) => item.$id === decodeURIComponent(generationId),
      )
      if (index === -1) {
        return json(
          404,
          error(
            404,
            'ai_generation_not_found',
            'AI generation with the requested ID could not be found.',
          ),
        )
      }
      if (method === 'DELETE') {
        state.generations.splice(index, 1)
        return noContent()
      }
      return json(200, state.generations[index])
    }

    // ---- Providers and their models ----
    if (apiPath === '/ai/providers' && method === 'GET') {
      const { rows, total } = applyQueries(state.providers, url)
      return json(200, { total, providers: rows })
    }
    const write = apiPath.match(
      /^\/ai\/providers\/(openai|anthropic|gemini|openrouter|custom)(?:\/([^/]+))?$/,
    )
    if (write && (method === 'POST' || method === 'PATCH')) {
      const [, type, providerId] = write
      const apiKey = typeof body?.apiKey === 'string' ? body.apiKey : ''
      if (apiKey.includes(state.invalidKey)) {
        return json(
          400,
          error(
            400,
            'ai_provider_key_invalid',
            'The provider rejected the API key. Check the key and update the provider.',
          ),
        )
      }
      if (method === 'POST') {
        const $id = String(body?.providerId)
        if ($id === 'appwrite' || $id === 'routers') {
          return json(
            400,
            error(
              400,
              'ai_provider_id_reserved',
              `Provider ID \`${$id}\` is reserved by Appwrite. Choose another ID.`,
            ),
          )
        }
        if (state.providers.some((item) => item.$id === $id)) {
          return json(
            409,
            error(
              409,
              'ai_provider_already_exists',
              'A provider with the same ID already exists in this project.',
            ),
          )
        }
        const next = provider($id, String(body?.name), type, {
          $createdAt: NOW,
          $updatedAt: NOW,
          enabled: body?.enabled !== false,
          models: (body?.models as string[]) ?? [],
          endpoint: type === 'custom' ? String(body?.endpoint) : '',
          retention: body?.retention !== false,
          training: body?.training !== false,
          region: (body?.region as string | null) ?? null,
          hint: hint(apiKey),
        })
        state.providers.push(next)
        return json(201, next)
      }
      const current = state.providers.find(
        (item) => item.$id === decodeURIComponent(providerId ?? ''),
      )
      if (!current) {
        return json(
          404,
          error(
            404,
            'ai_provider_not_found',
            'Provider with the requested ID could not be found.',
          ),
        )
      }
      const { apiKey: _apiKey, ...changes } = body ?? {}
      Object.assign(current, changes, { $updatedAt: NOW })
      if (apiKey) {
        current.hint = hint(apiKey)
        state.brokenProviders.delete(current.$id)
      }
      return json(200, current)
    }
    const read = apiPath.match(
      /^\/ai\/providers\/([^/]+)(?:\/models(?:\/(.+))?)?$/,
    )
    if (read) {
      const providerId = decodeURIComponent(read[1])
      const current = state.providers.find((item) => item.$id === providerId)
      if (!current) {
        return json(
          404,
          error(
            404,
            'ai_provider_not_found',
            'Provider with the requested ID could not be found.',
          ),
        )
      }
      if (!apiPath.includes('/models')) {
        if (method === 'DELETE') {
          state.providers = state.providers.filter((item) => item !== current)
          return noContent()
        }
        return json(200, current)
      }
      if (!current.enabled) {
        return json(
          403,
          error(
            403,
            'ai_provider_disabled',
            'The provider is disabled. Enable it to use it.',
          ),
        )
      }
      if (state.brokenProviders.has(providerId)) {
        return json(
          400,
          error(
            400,
            'ai_provider_key_invalid',
            'The provider rejected the API key. Check the key and update the provider.',
          ),
        )
      }
      const terms =
        providerId === 'appwrite'
          ? {}
          : {
              retention: current.retention,
              training: current.training,
              region: current.region,
            }
      // A provider lists its models narrowed to the ones it allows.
      const listed = (state.models[providerId] ?? state.models.default)
        .filter(
          (item) =>
            current.models.length === 0 ||
            current.models.some((entry) =>
              new RegExp(
                `^${entry
                  .split('*')
                  .map((part) => part.replace(/[.+?^${}()|[\]\\]/g, '\\$&'))
                  .join('.*')}$`,
              ).test(item.$id),
            ),
        )
        .map((item) => ({ ...item, providerId, ...terms }))
      if (read[2]) {
        const found = listed.find(
          (item) => item.$id === decodeURIComponent(read[2]),
        )
        return found
          ? json(200, found)
          : json(
              404,
              error(
                404,
                'ai_model_not_found',
                'The provider has no model with the requested ID.',
              ),
            )
      }
      const { rows, total } = applyQueries(listed, url)
      const filtered = queriesOf(url).some(
        (query) => query.method === 'contains',
      )
      return json(200, {
        total: filtered ? total : (state.modelTotals[providerId] ?? total),
        models: rows,
      })
    }

    state.unhandled.push(`${method} ${apiPath}`)
    return json(404, error(404, 'general_route_not_found', 'Not found'))
  })

  return state
}
