/**
 * Client-side Appwrite SDK Configuration
 *
 * This file provides both Console SDK and Project SDK instances for client-side use only.
 * All Appwrite operations are handled client-side.
 */

import { Account, Activities, Admin, Affiliates, Analytics, Apps, Avatars, Backups, Client, Console, Functions, Growth, ImageFormat, Locale, Logs, Manager, Messaging, Migrations, Oauth2, Project, Project as ProjectApi, Projects, Proxy, Realtime, Storage, Teams, Users, Vcs, Sites, Tokens, TablesDB, DocumentsDB, VectorsDB, Postgresql, Mysql, Mongo, Domains, Organization, Organizations, Presences, Usage, Webhooks, Notifications, Waf, Videos, Alerts, Monitors, Reviews } from '@appwrite.io/console'
import { Agent } from '@/lib/appwrite/agent'
import { Distribution } from '@/lib/appwrite/distribution'
import { Sandboxes } from '@/lib/appwrite/sandboxes'
import { Zero } from '@/lib/appwrite/zero'
import {
  getDebugEndpointBaseUrl,
  subscribeToDebugEndpointChange,
} from '@/lib/debug-endpoint'
import { wrapServiceObject } from '@/lib/appwrite/slow-call-reporting'
import { toResourceUrl } from '@/lib/appwrite/admin-resource-url'
import { getRuntimeConfig } from '@/lib/runtime-config'
import { resolveAppwriteEndpointFallback } from '@/lib/runtime-config-shared'
import { clearApiExplorerAuthStorage } from '@/lib/api-explorer/auth-storage'
import { clearConsoleAccountCache } from '@/lib/console-account-cache'
import {
  fetchConsoleAccount,
  registerConsoleAccountGet,
} from '@/lib/console-account-get'
import {
  CONSOLE_IMPERSONATION_TARGET_KEY,
  clearConsoleImpersonationSession,
} from '@/lib/console-impersonation'
import { resetFingerprintCache } from '@/lib/fingerprint'
import { getActiveLanguage } from '@/lib/i18n/active-language'
import { subscribeToDebugOverrides } from '@/lib/debug-overrides'
import { getActiveEnvironmentId } from '@/lib/active-environment'

/**
 * True when the endpoint host is a known multi-region Appwrite cloud host
 * (e.g. cloud.appwrite.io or cloud.staging.appwrite.io). For those hosts we
 * build regional URLs by prefixing the region subdomain; for single-node or
 * custom hosts we do not add a region subdomain.
 */
function isMultiRegionSupported(url: URL): boolean {
  const host = url.hostname.toLowerCase()
  return (
    host === 'cloud.appwrite.io' ||
    host.endsWith('.cloud.appwrite.io') ||
    host === 'cloud.staging.appwrite.io' ||
    host.endsWith('.cloud.staging.appwrite.io')
  )
}

/**
 * Single source of truth for API endpoints.
 * - Debug override (from debug menu) takes precedence when set.
 * - No region: returns base endpoint (override, runtime env, or profile-aware fallback).
 * - With region: when the base is a multi-region cloud host, returns
 *   region-specific endpoint by prefixing the region subdomain to the base
 *   host (e.g. base https://cloud.staging.appwrite.io/v1 → https://fra.cloud.staging.appwrite.io/v1).
 *   Follows the same pattern as the reference Console (getApiEndpoint + getSubdomain).
 */
export function getApiEndpoint(region?: string): string {
  let baseEndpoint: string

  if (typeof window !== 'undefined') {
    const debugBase = getDebugEndpointBaseUrl()
    if (debugBase) {
      baseEndpoint = debugBase
    } else {
      const config = getRuntimeConfig()
      baseEndpoint =
        config.appwriteEndpoint ||
        resolveAppwriteEndpointFallback(config.consoleProfile, window.location)
    }
  } else {
    const config = getRuntimeConfig()
    baseEndpoint =
      config.appwriteEndpoint ||
      (typeof window !== 'undefined'
        ? resolveAppwriteEndpointFallback(
            config.consoleProfile,
            window.location,
          )
        : resolveAppwriteEndpointFallback(config.consoleProfile))
  }

  if (!baseEndpoint) {
    throw new Error('VITE_APPWRITE_ENDPOINT is not configured')
  }

  let url: URL
  try {
    url = new URL(baseEndpoint)
  } catch {
    throw new Error('VITE_APPWRITE_ENDPOINT is not a valid URL')
  }

  const protocol = url.protocol
  const hostname = url.hostname
  const hostWithPort = url.port ? `${hostname}:${url.port}` : hostname

  const subdomain =
    region &&
    region.trim().toLowerCase() !== 'unknown' &&
    isMultiRegionSupported(url)
      ? `${region.trim().toLowerCase().replace(/\s+/g, '')}.`
      : ''

  return `${protocol}//${subdomain}${hostWithPort}/v1`
}

/** Compact endpoint label: host (with port when non-default) and path, without protocol. */
export function formatApiEndpointDisplay(endpoint: string): string {
  if (!endpoint) return ''

  try {
    const url = new URL(endpoint)
    const pathname = url.pathname || '/v1'
    return `${url.host}${pathname}`
  } catch {
    const match = endpoint.match(/https?:\/\/([^/]+)(\/.*)?/)
    if (match) {
      return `${match[1]}${match[2] || '/v1'}`
    }
    return endpoint.replace(/^https?:\/\//, '')
  }
}

/** Base endpoint (console / default). Use for console-level URLs. */
export function getBaseEndpoint(): string {
  return getApiEndpoint()
}

// Project region cache: when we fetch a project we register its region so forProject()
// and getProjectApiEndpoint use the correct regional endpoint.
const projectRegions = new Map<string, string>()

/**
 * Register a project's region so SDK uses the correct region endpoint for that project.
 * Called automatically when project is fetched; can be called explicitly if needed.
 */
export function setProjectRegion(
  projectId: string,
  region: string | undefined,
) {
  if (region && region.trim().toLowerCase() !== 'unknown') {
    projectRegions.set(
      projectId,
      region.trim().toLowerCase().replace(/\s+/g, ''),
    )
  }
}

/**
 * Get the cached region for a project (set when project is fetched).
 * Used when making console-region calls (e.g. upload CSV to console bucket).
 */
export function getProjectRegion(projectId: string): string | undefined {
  return projectRegions.get(projectId)
}

// Regions read from a public link, such as the embed player's. Nothing has
// checked them against the project, so they are kept apart from the registered
// regions above. A hint only picks the host while the project's region is not
// registered, and it never counts as registered: `getProjectRegion` does not
// return it, so `ensureProjectRegion` still looks the project up.
const projectRegionHints = new Map<string, string>()

/**
 * Suggest the region of a project the visitor cannot load, so its requests
 * can use the regional host. A registered region always takes precedence.
 */
export function setProjectRegionHint(projectId: string, region: string) {
  projectRegionHints.set(projectId, region)
}

/** The region a project is called in: the registered one, or else a hint. */
function requestRegion(projectId: string): string | undefined {
  return projectRegions.get(projectId) ?? projectRegionHints.get(projectId)
}

/**
 * Endpoint for project-scoped API calls and URL construction.
 * Uses cached region from setProjectRegion (populated when project is fetched),
 * or a hint from setProjectRegionHint when none is cached.
 * When neither is known, returns base endpoint.
 */
export function getProjectApiEndpoint(projectId: string): string {
  return getApiEndpoint(requestRegion(projectId))
}

function wrapConsoleAccountGet<T extends { account: Account }>(sdkRaw: T): T {
  sdkRaw.account.get = (() =>
    fetchConsoleAccount()) as typeof sdkRaw.account.get
  return sdkRaw
}

// Create Console SDK instance (raw, no slow-call wrapping)
function createConsoleSdkRaw(client: Client) {
  return {
    client,
    account: new Account(client),
    affiliates: new Affiliates(client),
    alerts: new Alerts(client),
    monitors: new Monitors(client),
    apps: new Apps(client),
    oauth2: new Oauth2(client),
    avatars: new Avatars(client),
    postgresql: new Postgresql(client),
    mysql: new Mysql(client),
    mongo: new Mongo(client),
    functions: new Functions(client),
    locale: new Locale(client),
    manager: new Manager(client),
    projects: new Projects(client),
    teams: new Teams(client),
    users: new Users(client),
    migrations: new Migrations(client),
    proxy: new Proxy(client),
    console: new Console(client),
    agent: new Agent(client),
    sites: new Sites(client),
    domains: new Domains(client),
    storage: new Storage(client),
    /**
     * Organization-scoped console API (`X-Appwrite-Organization`).
     * Required for `/organization/projects` and related org project routes.
     * Matches the reference console: `sdk.forConsole.organization(orgId)`.
     */
    organization(organizationId: string) {
      const id = String(organizationId ?? '').trim()
      if (!id) {
        throw new Error('Organization ID is required')
      }
      const organizationClient = new Client()
      installSetProjectWithHeader(organizationClient)
      organizationClient.setEndpoint(client.config.endpoint)
      if (client.config.project) {
        organizationClient.setProject(client.config.project)
      }
      if (client.config.locale) {
        organizationClient.setLocale(client.config.locale)
      }
      Object.assign(organizationClient.headers, client.getHeaders(), {
        'X-Appwrite-Organization': id,
      })
      return new Organization(organizationClient)
    },
    organizations: new Organizations(client),
    presences: new Presences(client),
    usage: new Usage(client),
    webhooks: new Webhooks(client),
    notifications: new Notifications(client),
    zero: new Zero(client),
  }
}

// Initialize clients
const endpoint = getApiEndpoint()

const clientConsole = new Client()
const clientProject = new Client()

/**
 * Upstream `Client.setProject` only stores `config.project`. Service methods
 * (`tablesDB.update`, etc.) pass `X-Appwrite-Project` from config on each call,
 * but raw `client.call` does not. Keep the shared console/project clients in
 * sync so `sdk.forProject(id)` / `setProject('console')` alone is enough for
 * every request on that instance.
 */
function installSetProjectWithHeader(client: Client) {
  const originalSetProject = client.setProject.bind(client)
  client.setProject = ((value: string) => {
    const projectId = String(value ?? '')
    client.headers['X-Appwrite-Project'] = projectId
    return originalSetProject(projectId)
  }) as Client['setProject']
}

installSetProjectWithHeader(clientConsole)
installSetProjectWithHeader(clientProject)

/**
 * One SDK per place a project request can act: an endpoint, a project and the
 * environment of it, or none for the project itself. Callers hold what
 * `sdk.forProject` returns across awaits (create then deploy, a chunked upload,
 * a bulk loop) while other queries ask for another project, or for the project
 * itself from inside one of its environments. One client retargeted on every
 * call sent the held handle's next request wherever the last caller pointed
 * it, which from inside an environment is production. Each handle has its own
 * client instead, and keeps acting where it was obtained.
 */
const projectSdks = new Map<string, ProjectSdkRaw>()

/**
 * An environment of a project is reached with the project's ID in
 * `X-Appwrite-Project` and the environment's ID in `X-Appwrite-Environment`;
 * it has no project ID of its own. Set on the client, so service methods and
 * raw `client.call` alike act in the environment; cleared for the project itself.
 */
export function applyEnvironmentHeader(
  client: Client,
  environmentId: string | null,
) {
  if (environmentId) {
    client.headers['X-Appwrite-Environment'] = environmentId
  } else {
    delete client.headers['X-Appwrite-Environment']
  }
}

// The SDK asks for the 2.3.0 response format, which leaves `passkey` out of
// `project.authMethods` for clients that predate it. This console knows the
// passkey method, so it asks for 2.4.0; servers without passkeys ignore it.
for (const client of [clientConsole, clientProject]) {
  client.headers['X-Appwrite-Response-Format'] = '2.4.0'
}

// Configure Console client
clientConsole.setEndpoint(endpoint).setProject('console')

// Configure Project client (will be set per-project via sdk.forProject)
clientProject.setEndpoint(endpoint).setMode('admin')

// Match server-side content (e.g. localized responses) to the active UI language.
clientConsole.setLocale(getActiveLanguage())
clientProject.setLocale(getActiveLanguage())

// Keep SDK locale in sync when the language changes (debug menu / storage event).
if (typeof window !== 'undefined') {
  subscribeToDebugOverrides(() => {
    const language = getActiveLanguage()
    if (clientConsole.config.locale !== language) {
      clientConsole.setLocale(language)
      for (const client of projectClients()) {
        client.setLocale(language)
      }
    }
  })
}

// When debug endpoint override changes, re-apply base endpoint to both clients
if (typeof window !== 'undefined') {
  subscribeToDebugEndpointChange(() => {
    const base = getApiEndpoint()
    clientConsole.setEndpoint(base)
    clientProject.setEndpoint(base)
    // Handles are kept per endpoint; the next call builds one for the new base
    projectSdks.clear()
    resetFingerprintCache()
  })
}

// Realtime instances: one per client (console vs project).
// For project subscriptions, call sdk.forProject(projectId) before subscribing
// so the project client has the correct project ID.
const realtimeConsole = new Realtime(clientConsole)
const realtimeProject = new Realtime(clientProject)

const IMPERSONATION_HEADER_KEYS = [
  'X-Appwrite-Impersonate-User-Id',
  'X-Appwrite-Impersonate-User-Email',
  'X-Appwrite-Impersonate-User-Phone',
] as const

function clearImpersonationHeaders(client: Client) {
  for (const key of IMPERSONATION_HEADER_KEYS) {
    delete client.headers[key]
  }
  const cfg = client.config as {
    impersonateuserid?: string
    impersonateuseremail?: string
    impersonateuserphone?: string
  }
  cfg.impersonateuserid = ''
  cfg.impersonateuseremail = ''
  cfg.impersonateuserphone = ''
}

/**
 * Some installs resolve an older `dist` build where `Client.prototype.setImpersonateUserId`
 * is missing even though newer sources include it. Mirror the SDK implementation so
 * impersonation always works when `headers` / `config` are present.
 */
function applyImpersonateUserIdToClient(client: Client, userId: string) {
  const id = userId.trim()
  if (!id) return

  const c = client as Client & {
    setImpersonateUserId?: (value: string) => Client
  }

  if (typeof c.setImpersonateUserId === 'function') {
    c.setImpersonateUserId(id)
    return
  }

  c.headers['X-Appwrite-Impersonate-User-Id'] = id
  const cfg = c.config as { impersonateuserid?: string }
  cfg.impersonateuserid = id
}

/**
 * Apply Console user impersonation on the main console client (and mirror on the
 * shared project client so project-scoped Console API calls use the same effective user).
 * Callers should persist session via `persistConsoleImpersonationSession` when starting.
 */
export function applyConsoleImpersonateUserId(targetUserId: string) {
  const id = String(targetUserId ?? '').trim()
  if (!id) return
  for (const client of [clientConsole, ...projectClients()]) {
    clearImpersonationHeaders(client)
    applyImpersonateUserIdToClient(client, id)
  }
}

/** Remove impersonation headers from console and project clients. */
export function clearConsoleImpersonateUser() {
  for (const client of [clientConsole, ...projectClients()]) {
    clearImpersonationHeaders(client)
  }
}

const CONSOLE_SDK_PROJECT_ID = 'console'

/**
 * Clears console auth state in the browser without calling Appwrite account APIs.
 * Use when the session cookie cannot be revoked via the API (e.g. account blocked with 403).
 *
 * - Clears operator impersonation.
 * - Removes Appwrite `cookieFallback` from localStorage (SDK uses it when cookies are restricted).
 * - Removes the API explorer's stored auth state, including project API keys.
 * - Clears in-memory session/JWT/key on the shared console and project clients.
 * - Best-effort expiry of `a_session_console` on the current document host (only works for
 *   non-httpOnly cookies; cross-site session cookies require a successful server sign-out).
 */
export function clearConsoleSessionLocally(): void {
  if (typeof window === 'undefined') return

  clearConsoleImpersonateUser()
  clearConsoleImpersonationSession()
  clearConsoleAccountCache()
  clearApiExplorerAuthStorage()

  try {
    window.localStorage.removeItem('cookieFallback')
  } catch {
    /* private mode */
  }

  const resetAuthOnClient = (client: Client) => {
    client.config.jwt = ''
    client.config.key = ''
    const cfg = client.config as { session?: string; cookie?: string }
    cfg.session = ''
    cfg.cookie = ''
    try {
      client.setCookie('')
    } catch {
      /* noop */
    }
  }
  resetAuthOnClient(clientConsole)
  for (const client of projectClients()) {
    resetAuthOnClient(client)
  }

  const cookieName = `a_session_${CONSOLE_SDK_PROJECT_ID}`
  const expired = 'Thu, 01 Jan 1970 00:00:00 GMT'
  const host = window.location.hostname
  const expire = (domain?: string) => {
    const d = domain ? `; domain=${domain}` : ''
    document.cookie = `${cookieName}=; expires=${expired}; path=/${d}`
  }
  expire()
  if (host) {
    expire(host)
    const parts = host.split('.')
    if (parts.length > 1) {
      expire(`.${parts.slice(-2).join('.')}`)
    }
  }
}

function restoreConsoleImpersonationFromSession() {
  try {
    const id = sessionStorage.getItem(CONSOLE_IMPERSONATION_TARGET_KEY)?.trim()
    if (id) {
      applyConsoleImpersonateUserId(id)
    }
  } catch {
    /* private mode / SSR */
  }
}

if (typeof window !== 'undefined') {
  restoreConsoleImpersonationFromSession()
}

/**
 * Site deployment screenshots are stored in console-owned storage. Preview URLs must use
 * project id `console` while targeting the project's regional API host (see
 * `getProjectApiEndpoint`), not the user's project id in the query string.
 */
export function getSiteScreenshotFilePreviewUrl(
  projectId: string,
  params: {
    bucketId: string
    fileId: string
    width?: number
    height?: number
    output?: ImageFormat
  },
): string {
  const c = new Client()
  Object.assign(c.config, clientConsole.config)
  Object.assign(c.headers, clientConsole.headers)
  c.setEndpoint(getProjectApiEndpoint(projectId)).setProject('console')
  return toResourceUrl(new Storage(c).getFilePreview(params))
}

/**
 * Public URL for a file shared with a file token. Built on a fresh client so
 * the link carries none of the console session's state (admin mode,
 * impersonation), and without the empty `impersonateuserid` the SDK appends.
 */
export function getFileTokenUrl(
  endpoint: string,
  projectId: string,
  mode: 'preview' | 'view' | 'download',
  params: { bucketId: string; fileId: string; token: string },
): string {
  const storage = new Storage(
    new Client().setEndpoint(endpoint).setProject(projectId),
  )
  const url = new URL(
    mode === 'preview'
      ? storage.getFilePreview(params)
      : mode === 'view'
        ? storage.getFileView(params)
        : storage.getFileDownload(params),
  )
  url.searchParams.delete('impersonateuserid')
  return url.toString()
}

/**
 * Realtime for console-scoped channels on the project's regional API host
 * (project id `console`, same session as the main console client).
 */
export function createRegionalConsoleRealtime(projectId: string): Realtime {
  const c = new Client()
  Object.assign(c.config, clientConsole.config)
  Object.assign(c.headers, clientConsole.headers)
  c.setEndpoint(getProjectApiEndpoint(projectId)).setProject('console')
  return new Realtime(c)
}

// Create a Project SDK instance (raw) on a client, wrapped below for slow-call reporting
const createProjectSdkRaw = (clientProject: Client) => ({
  client: clientProject,
  account: new Account(clientProject),
  activities: new Activities(clientProject),
  alerts: new Alerts(clientProject),
  monitors: new Monitors(clientProject),
  analytics: new Analytics(clientProject),
  apps: new Apps(clientProject),
  avatars: new Avatars(clientProject),
  backups: new Backups(clientProject),
  postgresql: new Postgresql(clientProject),
  mysql: new Mysql(clientProject),
  mongo: new Mongo(clientProject),
  functions: new Functions(clientProject),
  locale: new Locale(clientProject),
  logs: new Logs(clientProject),
  messaging: new Messaging(clientProject),
  project: new Project(clientProject),
  projectApi: new ProjectApi(clientProject),
  storage: new Storage(clientProject),
  tokens: new Tokens(clientProject),
  teams: new Teams(clientProject),
  users: new Users(clientProject),
  vcs: new Vcs(clientProject),
  proxy: new Proxy(clientProject),
  reviews: new Reviews(clientProject),
  distribution: new Distribution(clientProject),
  // Hand-written until a Console SDK release carries the sandboxes service.
  sandboxes: new Sandboxes(clientProject),
  migrations: new Migrations(clientProject),
  sites: new Sites(clientProject),
  tablesDB: new TablesDB(clientProject),
  documentsDB: new DocumentsDB(clientProject),
  vectorsDB: new VectorsDB(clientProject),
  waf: new Waf(clientProject),
  console: new Console(clientProject), // suggestions API, unified database list
  usage: new Usage(clientProject),
  videos: new Videos(clientProject),
  webhooks: new Webhooks(clientProject),
})

type ProjectSdkRaw = ReturnType<typeof createProjectSdkRaw>

/**
 * Every client project requests go out on: the shared one, which carries the
 * state they all start from (admin mode, locale, impersonation) and backs
 * project realtime, and each handle's own. State that changes after a handle
 * was created is applied to all of them.
 */
function projectClients(): Client[] {
  return [
    clientProject,
    ...Array.from(projectSdks.values(), (projectSdk) => projectSdk.client),
  ]
}

function projectSdkFor(
  endpoint: string,
  projectId: string,
  environmentId: string | null,
): ProjectSdkRaw {
  // A project ID and an environment ID are held to a-z, 0-9 and hyphen
  const key = [endpoint, projectId, environmentId ?? ''].join('|')

  let projectSdk = projectSdks.get(key)
  if (!projectSdk) {
    const client = new Client()
    installSetProjectWithHeader(client)
    Object.assign(client.config, clientProject.config)
    Object.assign(client.headers, clientProject.headers)
    client.setEndpoint(endpoint).setProject(projectId)
    applyEnvironmentHeader(client, environmentId)

    projectSdk = wrapServiceObject(
      createProjectSdkRaw(client) as Record<string, unknown>,
      'forProject',
    ) as ProjectSdkRaw
    projectSdks.set(key, projectSdk)
  }

  return projectSdk
}

const consoleSdkRawBase = createConsoleSdkRaw(clientConsole)
registerConsoleAccountGet(
  consoleSdkRawBase.account.get.bind(consoleSdkRawBase.account),
)
const consoleSdkRaw = wrapConsoleAccountGet(consoleSdkRawBase)

/**
 * Region that serves Appwrite Cloud's Admin API (`/v1/admin`). It answers only
 * there, for every region, and only to a console session of a user with the
 * `admin` flag.
 */
export const ADMIN_API_REGION = 'fra'

const adminServices = new Map<string, Admin>()

/**
 * Admin service on a client of its own: the manager region's endpoint, the
 * console project, and never an impersonation header, so an operator who is
 * impersonating someone still acts as themselves (the server refuses anyone
 * else anyway).
 */
function adminServiceFor(endpoint: string): Admin {
  let admin = adminServices.get(endpoint)
  if (!admin) {
    const client = new Client()
    installSetProjectWithHeader(client)
    client
      .setEndpoint(endpoint)
      .setProject(CONSOLE_SDK_PROJECT_ID)
      .setLocale(getActiveLanguage())
    admin = wrapServiceObject(
      { admin: new Admin(client) } as Record<string, unknown>,
      'forAdmin',
    ).admin as Admin
    adminServices.set(endpoint, admin)
  }
  return admin
}

const memberSdks = new Map<string, ProjectSdkRaw>()

/**
 * A project handle whose requests act as one console member of the project's
 * organization, through the impersonation header. Kept apart from
 * `projectSdks`, so starting or ending the operator's own impersonation does
 * not move it to another user.
 */
function memberSdkFor(
  endpoint: string,
  projectId: string,
  userId: string,
): ProjectSdkRaw {
  const key = [endpoint, projectId, userId].join('|')
  let projectSdk = memberSdks.get(key)
  if (!projectSdk) {
    const client = new Client()
    installSetProjectWithHeader(client)
    client
      .setEndpoint(endpoint)
      .setProject(projectId)
      .setMode('admin')
      .setLocale(getActiveLanguage())
    client.headers['X-Appwrite-Response-Format'] = '2.4.0'
    applyImpersonateUserIdToClient(client, userId)
    projectSdk = wrapServiceObject(
      createProjectSdkRaw(client) as Record<string, unknown>,
      'forProjectAs',
    ) as ProjectSdkRaw
    memberSdks.set(key, projectSdk)
  }
  return projectSdk
}

const consoleAsSdks = new Map<string, ReturnType<typeof createConsoleSdkRaw>>()

/**
 * A console handle whose requests act as console user `userId`, through the
 * impersonation header. The Users API keeps a user's memberships and sessions
 * from impersonators; read as the user, they are the user's own. Kept apart
 * from the main console client, so starting or ending the operator's own
 * impersonation does not move it to another user.
 */
function consoleSdkAs(endpoint: string, userId: string) {
  const key = [endpoint, userId].join('|')
  let consoleSdk = consoleAsSdks.get(key)
  if (!consoleSdk) {
    const client = new Client()
    installSetProjectWithHeader(client)
    client
      .setEndpoint(endpoint)
      .setProject(CONSOLE_SDK_PROJECT_ID)
      .setLocale(getActiveLanguage())
    applyImpersonateUserIdToClient(client, userId)
    consoleSdk = wrapServiceObject(
      createConsoleSdkRaw(client) as Record<string, unknown>,
      'forConsoleAs',
    ) as ReturnType<typeof createConsoleSdkRaw>
    consoleAsSdks.set(key, consoleSdk)
  }
  return consoleSdk
}

// Export SDK instances
export const sdk = {
  // Console SDK - for managing console-level resources (wrapped for slow-call reporting)
  forConsole: wrapServiceObject(
    consoleSdkRaw as Record<string, unknown>,
    'forConsole',
  ) as ReturnType<typeof createConsoleSdkRaw>,

  // Console SDK for specific region - for managing console-level resources in a specific region
  forConsoleIn(region: string) {
    const regionEndpoint = getApiEndpoint(region)
    const regionClient = new Client()
    regionClient
      .setEndpoint(regionEndpoint)
      .setProject('console')
      .setLocale(getActiveLanguage())
    return wrapServiceObject(
      wrapConsoleAccountGet(createConsoleSdkRaw(regionClient)) as Record<
        string,
        unknown
      >,
      'forConsoleIn',
    ) as ReturnType<typeof createConsoleSdkRaw>
  },

  /**
   * Appwrite Cloud's Admin API, in the region that serves it. For console
   * users with the `admin` flag; see `ADMIN_API_REGION`.
   */
  forAdmin(): Admin {
    return adminServiceFor(getApiEndpoint(ADMIN_API_REGION))
  },

  /**
   * Console SDK that acts as console user `userId`, for operators with the
   * `impersonator` flag. The Admin panel reads a user's organizations and
   * sessions with it. Audit logs name the operator as the impersonator.
   */
  forConsoleAs(userId: string) {
    return consoleSdkAs(getApiEndpoint(), userId)
  },

  /**
   * Project SDK that acts as `userId`, a console member of the project's
   * organization, for operators with the `impersonator` flag. The Admin panel
   * lists a project's resources with it. Audit logs name the operator as the
   * impersonator of that member.
   */
  forProjectAs(projectId: string, region: string | undefined, userId: string) {
    return memberSdkFor(getApiEndpoint(region), projectId, userId)
  },

  /**
   * Growth service on a client that never sends cookies. Cloud serves
   * `/growth/*` with `origin: *`, where browsers reject credentialed requests,
   * so the console identity goes in `jwt` instead.
   */
  forGrowth(endpoint: string, jwt: string | null): Growth {
    const growthClient = new Client()
    growthClient
      .setEndpoint(endpoint)
      .setProject('console')
      .setLocale(getActiveLanguage())
      .setCredentials('omit')
    if (jwt) {
      growthClient.setJWT(jwt)
    }
    return new Growth(growthClient)
  },

  // Project SDK - for managing project-specific resources.
  // Endpoint is set from cached region (setProjectRegion when project is fetched) or explicit region param.
  // Always fetch project first in loaders so region is cached before project-scoped calls.
  // A page that cannot fetch the project (the public player) gives a hint instead.
  //
  // Inside an environment of the project (the working context kept by
  // `@/lib/active-environment`), every call acts in that environment. The few calls meant for
  // the project itself while there, such as listing its environments, pass
  // `environment: null`; a caller that knows another environment names it.
  forProject(
    projectId: string,
    region?: string,
    options: { environment?: string | null } = {},
  ) {
    const effectiveRegion = region ?? requestRegion(projectId)
    const projectEndpoint = getApiEndpoint(effectiveRegion)
    const environmentId =
      options.environment === undefined
        ? getActiveEnvironmentId(projectId)
        : options.environment || null

    // The shared client still follows the last call: project realtime reads its
    // project from it. No request made through a handle goes out on it.
    if (projectEndpoint !== clientProject.config.endpoint) {
      clientProject.setEndpoint(projectEndpoint)
    }
    if (projectId !== clientProject.config.project) {
      clientProject.setProject(projectId)
    }
    applyEnvironmentHeader(clientProject, environmentId)

    return projectSdkFor(projectEndpoint, projectId, environmentId)
  },

  /**
   * Realtime for console-level subscriptions (sites, functions, deployments,
   * executions, migrations, platform ping, rules). Uses project = 'console'.
   * Prefer `registerConsoleRealtimeListener` from `@/lib/realtime` so the app
   * keeps a single WebSocket; direct subscribe() here forces reconnects when
   * combined with other features.
   */
  getConsoleRealtime(): Realtime {
    return realtimeConsole
  },

  /**
   * Realtime for project-level subscriptions. Call sdk.forProject(projectId)
   * before subscribing so the client has the correct project ID.
   * Only one project subscription scope should be active at a time; close
   * the subscription before switching to another project.
   */
  getProjectRealtime(): Realtime {
    return realtimeProject
  },
}

// Export types for TypeScript
export type ConsoleSdk = ReturnType<typeof createConsoleSdkRaw>
export type ProjectSdk = ProjectSdkRaw
