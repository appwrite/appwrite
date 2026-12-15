import { describe, expect, test } from 'bun:test'
import yaml from 'js-yaml'
import {
  type ComposeDatabase,
  type ComposeTopology,
  generateCompose,
} from '@/lib/docs/compose-generator/generate'

type Compose = {
  services: Record<string, { environment?: string[] }>
  volumes: Record<string, { name?: string } | null>
}

const databases: ComposeDatabase[] = ['postgresql', 'mariadb', 'mongodb']
const topologies: ComposeTopology[] = ['combined', 'separate']
const installations = databases.flatMap((database) =>
  topologies.flatMap((topology) =>
    [true, false].map((autogravity) => ({ database, topology, autogravity })),
  ),
)

describe('generateCompose', () => {
  test.each(installations)(
    'limits orchestrator jobs to the builds and distribution volumes (%o)',
    (options) => {
      const compose = yaml.load(generateCompose(options)) as Compose

      const allowed = (compose.services.orchestrator?.environment ?? []).filter(
        (variable) => variable.startsWith('ALLOWED_VOLUMES='),
      )

      expect(allowed).toEqual([
        'ALLOWED_VOLUMES=${_APP_BUILDS_VOLUME:-appwrite-builds},${_APP_DISTRIBUTION_VOLUME:-appwrite-distribution}',
      ])
      expect(compose.volumes['appwrite-builds']?.name).toBe('appwrite-builds')
      expect(compose.volumes['appwrite-distribution']?.name).toBe(
        'appwrite-distribution',
      )
    },
  )
})
