import { describe, expect, test } from 'bun:test'
import { load } from 'js-yaml'
import {
  HTTPS_REDIRECT_LABELS,
  generateCompose,
  generateEnv,
  type ComposeDatabase,
  type ComposeOptions,
  type ComposeTopology,
} from '@/lib/docs/compose-generator/generate'

type Service = { labels?: string[] }
type Compose = { services: Record<string, Service> }

const ROUTER = 'appwrite_https_redirect'
const DATABASES: ComposeDatabase[] = ['postgresql', 'mariadb', 'mongodb']
const TOPOLOGIES: ComposeTopology[] = ['combined', 'separate']

const EXPECTED_LABELS = [
  'traefik.http.routers.appwrite_https_redirect.entrypoints=appwrite_web',
  'traefik.http.routers.appwrite_https_redirect.rule=(Host(`${_APP_DOMAIN}`) || Host(`${_APP_CONSOLE_DOMAIN:-${_APP_DOMAIN}}`)) && !Host(`localhost`) && !PathPrefix(`/.well-known/acme-challenge`)',
  'traefik.http.routers.appwrite_https_redirect.priority=2000',
  'traefik.http.routers.appwrite_https_redirect.middlewares=appwrite_https_redirect',
  'traefik.http.routers.appwrite_https_redirect.service=noop@internal',
  'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.scheme=https',
  'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.permanent=true',
]

function optionsFor(https: boolean): ComposeOptions[] {
  return DATABASES.flatMap((database) =>
    TOPOLOGIES.flatMap((topology) =>
      [true, false].map((autogravity) => ({
        database,
        topology,
        autogravity,
        https,
      })),
    ),
  )
}

function describeOptions(options: ComposeOptions): string {
  return `${options.database}, ${options.topology}, autogravity ${options.autogravity}`
}

function forceHttps(options: ComposeOptions): string | undefined {
  return generateEnv(options).match(/^_APP_OPTIONS_FORCE_HTTPS=(.*)$/m)?.[1]
}

describe('compose generator with https enabled', () => {
  test('matches the labels the installer renders', () => {
    expect([...HTTPS_REDIRECT_LABELS]).toEqual(EXPECTED_LABELS)
  })

  for (const options of optionsFor(true)) {
    test(`redirects to https on the appwrite service only for ${describeOptions(options)}`, () => {
      const output = generateCompose(options)
      const compose = load(output) as Compose
      const plain = load(
        generateCompose({ ...options, https: false }),
      ) as Compose

      expect(compose.services.appwrite?.labels).toEqual([
        ...(plain.services.appwrite?.labels ?? []),
        ...EXPECTED_LABELS,
      ])

      const others = Object.entries(compose.services)
        .filter(([name]) => name !== 'appwrite')
        .filter(([, service]) => JSON.stringify(service).includes(ROUTER))
        .map(([name]) => name)
      expect(others).toEqual([])

      expect(output).not.toContain('redirectscheme.port')
      expect(forceHttps(options)).toBe('enabled')
    })
  }
})

describe('compose generator with https disabled', () => {
  for (const options of optionsFor(false)) {
    test(`serves plain http for ${describeOptions(options)}`, () => {
      const output = generateCompose(options)
      load(output)

      expect(output).not.toContain(ROUTER)
      expect(forceHttps(options)).toBe('disabled')
    })
  }
})
