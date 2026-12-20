import { describe, expect, test } from 'bun:test'
import { load } from 'js-yaml'
import {
  generateCompose,
  type ComposeOptions,
} from '@/lib/docs/compose-generator/generate'

type Service = {
  networks?: string[] | Record<string, unknown>
  environment?: string[]
}
type Compose = {
  services: Record<string, Service>
  networks: Record<string, unknown>
}

const OPTIONS: ComposeOptions[] = [
  {
    database: 'postgresql',
    topology: 'combined',
    autogravity: false,
    https: true,
  },
  {
    database: 'mariadb',
    topology: 'separate',
    autogravity: true,
    https: false,
  },
  { database: 'mongodb', topology: 'combined', autogravity: true, https: true },
]

describe('generated compose', () => {
  for (const options of OPTIONS) {
    test(`runs builds on their own network for ${options.database}, ${options.topology}`, () => {
      const compose = load(generateCompose(options)) as Compose
      const environment = compose.services.orchestrator?.environment ?? []

      expect(environment).toContain('ORCHESTRATOR_NETWORK=builds')
      expect(environment).toContain('DOCKER_NETWORK=builds')
      expect(compose.networks).toHaveProperty('builds')

      const members = Object.entries(compose.services)
        .filter(([, service]) => {
          const networks = service.networks ?? []
          return (
            Array.isArray(networks) ? networks : Object.keys(networks)
          ).includes('builds')
        })
        .map(([name]) => name)
        .sort()

      expect(members).toEqual(['appwrite', 'orchestrator'])
    })
  }
})
