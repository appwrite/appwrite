import { isProductOwnedDedicatedDatabase, isPostgresDedicatedEngine } from '@/lib/database-routes'
import { isDedicatedDatabaseReady } from '@/lib/databases/dedicated-database-status'
import { isMysqlEngine } from '@/lib/databases/native-database-engines'

/** Protections a native dedicated database can be missing, in banner order. */
export type DedicatedDatabaseSafeguard = 'replicas' | 'pitr' | 'backups'

/** What each missing protection means, for the banner and nav warnings. */
export const DEDICATED_DB_SAFEGUARD_DESCRIPTIONS: Record<
  DedicatedDatabaseSafeguard,
  string
> = {
  replicas: 'No read replicas, so a primary failure takes it offline.',
  pitr: 'Point-in-time recovery is off.',
  backups: 'No scheduled backups.',
}

/**
 * The database settings section that turns each protection on. Backups have
 * their own page, so they have no settings section.
 */
export const DEDICATED_DB_SAFEGUARD_SETTINGS_SECTION: Record<
  DedicatedDatabaseSafeguard,
  'replication' | 'pitr' | null
> = {
  replicas: 'replication',
  pitr: 'pitr',
  backups: null,
}

export const MIN_DEDICATED_DB_PITR_RETENTION_DAYS = 1
/** Cloud's default `maxPitrRetentionDays`; the API rejects longer windows. */
export const MAX_DEDICATED_DB_PITR_RETENTION_DAYS = 35
/** What Cloud uses when a database turns PITR on without a retention. */
export const DEFAULT_DEDICATED_DB_PITR_RETENTION_DAYS = 7

/**
 * The daily preset from the Backups page. Every plan with backups allows it,
 * including those limited to one policy, so the banner never asks for more.
 */
export const DEDICATED_DB_DAILY_BACKUP_POLICY = {
  name: 'Daily backup',
  schedule: '0 2 * * *',
  retention: 7,
} as const

type SafeguardInput = {
  replicas?: number | null
  pitr?: boolean | null
}

/**
 * What a database lacks. `backupPolicyCount` is `null` while the policies
 * load or when the console has no backups, so no backup gap is reported then.
 */
export function getDedicatedDatabaseSafeguardGaps(
  database: SafeguardInput,
  backupPolicyCount: number | null,
): DedicatedDatabaseSafeguard[] {
  const gaps: DedicatedDatabaseSafeguard[] = []
  if ((database.replicas ?? 0) === 0) gaps.push('replicas')
  if (database.pitr !== true) gaps.push('pitr')
  if (backupPolicyCount === 0) gaps.push('backups')
  return gaps
}

/**
 * Dismissal is per set of gaps: dismissing "no replicas" does not hide a
 * later "PITR off", and fixing a gap brings no dismissed banner back.
 */
export function dedicatedDatabaseSafeguardsBannerId(
  databaseId: string,
  gaps: readonly DedicatedDatabaseSafeguard[],
): string {
  return `dedicated-db-safeguards-${databaseId}-${gaps.join('.')}`
}

export function projectDedicatedDatabaseSafeguardsBannerId(
  projectId: string,
): string {
  return `dedicated-db-safeguards-project-${projectId}`
}

type ListedDedicatedDatabase = SafeguardInput & {
  $id: string
  name: string
  status?: string | null
  engine?: string | null
  api?: string | null
}

/**
 * Ready PostgreSQL and MySQL databases with no replicas or no PITR. Product
 * databases on dedicated compute are left out: they have no banner to send
 * people to. Backup policies are per-database requests, so they are not
 * counted here.
 */
export function listUnprotectedDedicatedDatabases<
  T extends ListedDedicatedDatabase,
>(databases: readonly T[]): T[] {
  return databases.filter(
    (database) =>
      isDedicatedDatabaseReady(database.status) &&
      !isProductOwnedDedicatedDatabase(database) &&
      (isPostgresDedicatedEngine(database.engine) ||
        isMysqlEngine(database.engine)) &&
      getDedicatedDatabaseSafeguardGaps(database, null).length > 0,
  )
}
