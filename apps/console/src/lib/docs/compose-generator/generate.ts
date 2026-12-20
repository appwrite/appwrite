import {
  APPWRITE_VERSION,
  AUTOGRAVITY_SERVICE,
  CLICKHOUSE_CONFIG_XML,
  CLICKHOUSE_INIT_SH,
  COMPOSE_NETWORKS,
  COMPOSE_PREFIX,
  COMPOSE_SERVICES,
  COMPOSE_VOLUMES,
  DATABASE_SERVICES,
  DATABASE_VOLUMES,
  ENV_TEMPLATE,
  MONGO_ENTRYPOINT_SH,
  MONGO_INIT_JS,
  TOPOLOGY_SERVICES,
} from './composeData'

export type ComposeDatabase = 'postgresql' | 'mariadb' | 'mongodb'
export type ComposeTopology = 'combined' | 'separate'

export type ComposeOptions = {
  database: ComposeDatabase
  topology: ComposeTopology
  autogravity: boolean
  https: boolean
}

const AUTOGRAVITY_HOST = `http://${AUTOGRAVITY_SERVICE}:8080`

const HTTPS_REDIRECT_SERVICE = 'appwrite'

export const HTTPS_REDIRECT_LABELS: readonly string[] = [
  'traefik.http.routers.appwrite_https_redirect.entrypoints=appwrite_web',
  'traefik.http.routers.appwrite_https_redirect.rule=(Host(`${_APP_DOMAIN}`) || Host(`${_APP_CONSOLE_DOMAIN:-${_APP_DOMAIN}}`)) && !Host(`localhost`) && !PathPrefix(`/.well-known/acme-challenge`)',
  'traefik.http.routers.appwrite_https_redirect.priority=2000',
  'traefik.http.routers.appwrite_https_redirect.middlewares=appwrite_https_redirect',
  'traefik.http.routers.appwrite_https_redirect.service=noop@internal',
  'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.scheme=https',
  'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.permanent=true',
]

const LABELS_PATTERN = /^ {4}labels:(?:\n {6}- .*)+/m

const DATABASE_PORTS: Record<ComposeDatabase, string> = {
  postgresql: '5432',
  mariadb: '3306',
  mongodb: '27017',
}

export { APPWRITE_VERSION }

/**
 * Assembles a flat docker-compose.yml for the selected database, worker
 * topology, and AutoGravity choices, mirroring the filtering the
 * Appwrite installer performs (src/Appwrite/Docker/Compose/Generator.php).
 * AutoGravity is not an installer option; the installer always ships the
 * container and leaves _APP_AUTOGRAVITY_HOST empty, so the feature is off.
 * The generator instead drops the container and its depends_on entry when
 * AutoGravity is off, and fills the host when it is on. With HTTPS on, the
 * appwrite service carries the installer's HTTP-to-HTTPS redirect router.
 */
export function generateCompose({
  database,
  topology,
  autogravity,
  https,
}: ComposeOptions): string {
  const excluded = new Set<string>([
    ...DATABASE_SERVICES.filter((service) => service !== database),
    ...TOPOLOGY_SERVICES[topology === 'combined' ? 'separate' : 'combined'],
  ])
  if (!autogravity) excluded.add(AUTOGRAVITY_SERVICE)

  const excludedVolumes = new Set(
    Object.entries(DATABASE_VOLUMES)
      .filter(([db]) => db !== database)
      .flatMap(([, volumes]) => volumes),
  )

  const services = COMPOSE_SERVICES.filter((s) => !excluded.has(s.name))
    .map((s) =>
      https && s.name === HTTPS_REDIRECT_SERVICE
        ? addHttpsRedirect(s.block)
        : s.block,
    )
    .map((block) =>
      autogravity
        ? block
        : block.replace(
            new RegExp(`^[ \\t]+- ${AUTOGRAVITY_SERVICE}\\n`, 'm'),
            '',
          ),
    )
    .join('\n')
  const volumes = COMPOSE_VOLUMES.filter((v) => !excludedVolumes.has(v.name))
    .map((v) => v.block)
    .join('\n')

  const compose = `${COMPOSE_PREFIX}\n${services}\n${COMPOSE_NETWORKS}\nvolumes:\n${volumes}\n`
  return compose.replaceAll('${_APP_DB_HOST:-postgresql}', database)
}

function addHttpsRedirect(block: string): string {
  return block.replace(LABELS_PATTERN, (labels) =>
    [labels, ...HTTPS_REDIRECT_LABELS.map((label) => `      - ${label}`)].join(
      '\n',
    ),
  )
}

function randomJobsSecret(): string {
  const bytes = new Uint8Array(32)
  globalThis.crypto.getRandomValues(bytes)
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join(
    '',
  )
}

// URL-safe base64, so it needs no escaping in .env, DSNs or healthchecks.
// A leading "-" reads as a flag where a healthcheck passes it as its own argument.
function randomPassword(): string {
  const bytes = new Uint8Array(24)
  let password: string
  do {
    globalThis.crypto.getRandomValues(bytes)
    password = btoa(String.fromCharCode(...bytes))
      .replaceAll('+', '-')
      .replaceAll('/', '_')
  } while (password.startsWith('-'))
  return password
}

export function generateEnv({
  database,
  autogravity,
  https,
}: Omit<ComposeOptions, 'topology'> & { topology?: ComposeTopology }): string {
  const clickhousePassword = randomPassword()
  const clickhouseDsn = `http://appwrite:${clickhousePassword}@clickhouse:8123/appwrite`
  return (
    ENV_TEMPLATE.replace(/^_APP_DB_ADAPTER=.*$/m, `_APP_DB_ADAPTER=${database}`)
      .replace(/^_APP_DB_HOST=.*$/m, `_APP_DB_HOST=${database}`)
      .replace(/^_APP_DB_PORT=.*$/m, `_APP_DB_PORT=${DATABASE_PORTS[database]}`)
      .replace(
        /^_APP_AUTOGRAVITY_HOST=.*$/m,
        `_APP_AUTOGRAVITY_HOST=${autogravity ? AUTOGRAVITY_HOST : ''}`,
      )
      .replace(
        /^_APP_OPTIONS_FORCE_HTTPS=.*$/m,
        `_APP_OPTIONS_FORCE_HTTPS=${https ? 'enabled' : 'disabled'}`,
      )
      // The template is Appwrite's development .env, whose mock breach checker
      // is refused once _APP_ENV is production; ship the installer's default.
      .replace(
        /^_APP_PWNED_PASSWORDS_DSN=.*$/m,
        '_APP_PWNED_PASSWORDS_DSN=none://localhost',
      )
      // Its mock push targets only exist in Appwrite's test stack.
      .replace(
        /^_APP_NOTIFICATIONS_PUSH_APNS=.*$/m,
        '_APP_NOTIFICATIONS_PUSH_APNS=',
      )
      .replace(
        /^_APP_NOTIFICATIONS_PUSH_FCM=.*$/m,
        '_APP_NOTIFICATIONS_PUSH_FCM=',
      )
      .replace(
        /^_APP_JOBS_SECRET=.*$/m,
        `_APP_JOBS_SECRET=${randomJobsSecret()}`,
      )
      .replace(
        /^_APP_SIGNING_KEY_V1=.*$/m,
        `_APP_SIGNING_KEY_V1=${randomJobsSecret()}`,
      )
      // One set of passwords per install instead of the template's shared ones.
      .replace(/^_APP_DB_PASS=.*$/m, `_APP_DB_PASS=${randomPassword()}`)
      .replace(
        /^_APP_DB_ROOT_PASS=.*$/m,
        `_APP_DB_ROOT_PASS=${randomPassword()}`,
      )
      .replace(/^_APP_USAGE_PASS=.*$/m, `_APP_USAGE_PASS=${clickhousePassword}`)
      .replace(
        /^_APP_CONNECTIONS_DB_USAGE=.*$/m,
        `_APP_CONNECTIONS_DB_USAGE=${clickhouseDsn}`,
      )
      .replace(
        /^_APP_CONNECTIONS_DB_EXECUTIONS=.*$/m,
        `_APP_CONNECTIONS_DB_EXECUTIONS=${clickhouseDsn}`,
      )
  )
}

export type GeneratedFile = {
  filename: string
  content: string
  language: 'yaml' | 'bash' | 'javascript' | 'markup'
}

/** Every file the user needs to place next to docker-compose.yml. */
export function generateFiles(options: ComposeOptions): GeneratedFile[] {
  const files: GeneratedFile[] = [
    {
      filename: 'docker-compose.yml',
      content: generateCompose(options),
      language: 'yaml',
    },
    { filename: '.env', content: generateEnv(options), language: 'bash' },
    {
      filename: 'clickhouse-config.xml',
      content: CLICKHOUSE_CONFIG_XML,
      language: 'markup',
    },
    {
      filename: 'clickhouse-init.sh',
      content: CLICKHOUSE_INIT_SH,
      language: 'bash',
    },
  ]
  if (options.database === 'mongodb') {
    files.push(
      {
        filename: 'mongo-init.js',
        content: MONGO_INIT_JS,
        language: 'javascript',
      },
      {
        filename: 'mongo-entrypoint.sh',
        content: MONGO_ENTRYPOINT_SH,
        language: 'bash',
      },
    )
  }
  return files
}
