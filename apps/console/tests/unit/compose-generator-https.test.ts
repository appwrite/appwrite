import { describe, expect, test } from 'bun:test'
import { load } from 'js-yaml'
import { HTTPS_REDIRECT_LABELS } from '@/lib/docs/compose-generator/composeData'
import {
  generateCompose,
  generateEnv,
  HTTPS_REDIRECT_AVAILABLE,
  type ComposeDatabase,
  type ComposeOptions,
  type ComposeTopology,
} from '@/lib/docs/compose-generator/generate'

type Service = { labels?: string[] }
type Compose = { services: Record<string, Service> }

const ROUTER = 'appwrite_https_redirect'
const DATABASES: ComposeDatabase[] = ['postgresql', 'mariadb', 'mongodb']
const TOPOLOGIES: ComposeTopology[] = ['combined', 'separate']

const ROUTER_LABEL = `traefik.http.routers.${ROUTER}`
const MIDDLEWARE_LABEL = `traefik.http.middlewares.${ROUTER}.redirectscheme`
const FORCE_HTTPS = '_APP_OPTIONS_FORCE_HTTPS='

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
  return generateEnv(options)
    .split('\n')
    .find((line) => line.startsWith(FORCE_HTTPS))
    ?.slice(FORCE_HTTPS.length)
}

function label(key: string): string | undefined {
  return HTTPS_REDIRECT_LABELS.find((line) =>
    line.startsWith(`${key}=`),
  )?.slice(key.length + 1)
}

describe.if(HTTPS_REDIRECT_AVAILABLE)(
  'compose generator with https enabled',
  () => {
    test('permanently redirects the web entrypoint except localhost and acme challenges', () => {
      expect(label(`${ROUTER_LABEL}.entrypoints`)).toBe('appwrite_web')
      expect(label(`${ROUTER_LABEL}.middlewares`)).toBe(ROUTER)
      expect(label(`${MIDDLEWARE_LABEL}.scheme`)).toBe('https')
      expect(label(`${MIDDLEWARE_LABEL}.permanent`)).toBe('true')
      expect(label(`${MIDDLEWARE_LABEL}.port`)).toBeUndefined()

      const rule = label(`${ROUTER_LABEL}.rule`)
      expect(rule).toContain('!Host(`localhost`)')
      expect(rule).toContain('!PathPrefix(`/.well-known/acme-challenge`)')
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
          ...HTTPS_REDIRECT_LABELS,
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
  },
)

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

describe('compose generator for a release without the https redirect', () => {
  for (const options of optionsFor(true)) {
    test(`adds no redirect for ${describeOptions(options)}`, () => {
      const output = generateCompose(options, {
        service: null,
        labels: [],
      })
      load(output)

      expect(output).not.toContain(ROUTER)
      expect(output).toBe(generateCompose({ ...options, https: false }))
      expect(
        generateCompose(options, { service: 'appwrite', labels: [] }),
      ).toBe(output)
    })
  }
})
