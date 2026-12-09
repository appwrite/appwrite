import type { Models } from '@appwrite.io/console'
import { isNativeDedicatedDatabase } from '@/lib/database-routes'
import { engineFromDatabaseTypeValue } from '@/lib/databases/database-type'

export const PREVIEW_DATABASE_OFF = ''

export const PREVIEW_DATABASE_OFF_VALUE = '_off'

export const PREVIEW_DATABASE_ENGINES = ['postgresql', 'mysql'] as const

export type PreviewDatabaseEngine = (typeof PREVIEW_DATABASE_ENGINES)[number]

export const PREVIEW_DATABASE_ENGINE_LABELS: Record<
  PreviewDatabaseEngine,
  string
> = {
  postgresql: 'PostgreSQL',
  mysql: 'MySQL',
}

export type PreviewDatabaseOption = {
  id: string
  name: string
  engine: PreviewDatabaseEngine | null
}

type PreviewDatabaseCandidate = Pick<
  Models.DedicatedDatabase,
  '$id' | 'name' | 'api' | 'engine'
>

export function previewDatabaseEngine(
  database: Pick<Models.DedicatedDatabase, 'engine'>,
): PreviewDatabaseEngine | null {
  const engine = engineFromDatabaseTypeValue(database.engine)
  return PREVIEW_DATABASE_ENGINES.find((value) => value === engine) ?? null
}

export function isPreviewDatabaseCandidate(
  database: PreviewDatabaseCandidate,
): boolean {
  return (
    isNativeDedicatedDatabase(database) &&
    previewDatabaseEngine(database) !== null
  )
}

export function listPreviewDatabaseOptions(
  databases: readonly PreviewDatabaseCandidate[],
  selectedId: string,
): PreviewDatabaseOption[] {
  const options: PreviewDatabaseOption[] = databases
    .filter(isPreviewDatabaseCandidate)
    .map((database) => ({
      id: database.$id,
      name: database.name || database.$id,
      engine: previewDatabaseEngine(database),
    }))
  const selectedMissing =
    selectedId !== PREVIEW_DATABASE_OFF &&
    !options.some((option) => option.id === selectedId)
  if (selectedMissing) {
    options.push({ id: selectedId, name: selectedId, engine: null })
  }
  return options
}

export function toPreviewDatabaseSelectValue(databaseId: string): string {
  return databaseId === PREVIEW_DATABASE_OFF
    ? PREVIEW_DATABASE_OFF_VALUE
    : databaseId
}

export function fromPreviewDatabaseSelectValue(value: string): string {
  return value === PREVIEW_DATABASE_OFF_VALUE ? PREVIEW_DATABASE_OFF : value
}
