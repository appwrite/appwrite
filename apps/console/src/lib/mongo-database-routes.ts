export const MONGO_DB_KIND = 'mongo' as const

export type MongoNavParams = {
  projectId: string
  databaseId: string
  collectionId?: string
}

/** Collection-level views (tabs in the collection header). */
export type MongoCollectionTab =
  | 'documents'
  | 'aggregations'
  | 'schema'
  | 'indexes'
  | 'validation'
  | 'settings'

/** Database-level views (sidebar nav below the collections). */
export type MongoDatabaseTab =
  | 'shell'
  | 'performance'
  | 'monitor'
  | 'backups'
  | 'connections'
  | 'settings'

export const MONGO_DATABASE_TAB_LABELS: Record<MongoDatabaseTab, string> = {
  shell: 'Shell',
  performance: 'Performance',
  monitor: 'Monitor',
  backups: 'Backups',
  connections: 'Connections',
  settings: 'Settings',
}

export const MONGO_COLLECTION_TAB_LABELS: Record<MongoCollectionTab, string> = {
  documents: 'Documents',
  aggregations: 'Aggregations',
  schema: 'Schema',
  indexes: 'Indexes',
  validation: 'Validation',
  settings: 'Settings',
}

export const MONGO_COLLECTION_TABS: MongoCollectionTab[] = [
  'documents',
  'aggregations',
  'schema',
  'indexes',
  'validation',
  'settings',
]

/** Collection names arrive URL-encoded; normalize them to the real name. */
export function normalizeMongoCollectionRouteId(collectionId: string): string {
  try {
    return decodeURIComponent(collectionId)
  } catch {
    return collectionId
  }
}

type MongoNavBase = {
  projectId: string
  databaseId: string
}

function mongoDatabaseTabRoute<const T extends string>(
  to: T,
  params: MongoNavBase,
) {
  return {
    to,
    params: { projectId: params.projectId, databaseId: params.databaseId },
    search: {} as Record<string, never>,
  }
}

/** Typed route helpers for dedicated MongoDB databases. */
export function mongoNav(params: MongoNavBase) {
  const base = { projectId: params.projectId, databaseId: params.databaseId }

  return {
    /** The database index, which opens the first collection or the shell. */
    root() {
      return {
        to: '/projects/$projectId/databases/mongo/$databaseId' as const,
        params: base,
      }
    },
    collection(p: { collectionId: string }) {
      const collectionBase = { ...base, collectionId: p.collectionId }
      return {
        documents() {
          return {
            to: '/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/documents' as const,
            params: collectionBase,
          }
        },
        aggregations() {
          return {
            to: '/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/aggregations' as const,
            params: collectionBase,
          }
        },
        schema() {
          return {
            to: '/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/schema' as const,
            params: collectionBase,
          }
        },
        indexes() {
          return {
            to: '/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/indexes' as const,
            params: collectionBase,
          }
        },
        validation() {
          return {
            to: '/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/validation' as const,
            params: collectionBase,
          }
        },
        settings() {
          return {
            to: '/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/settings' as const,
            params: collectionBase,
          }
        },
        tab(tab: MongoCollectionTab) {
          return this[tab]()
        },
      }
    },
    shell() {
      return mongoDatabaseTabRoute(
        '/projects/$projectId/databases/mongo/$databaseId/shell' as const,
        base,
      )
    },
    performance() {
      return mongoDatabaseTabRoute(
        '/projects/$projectId/databases/mongo/$databaseId/performance' as const,
        base,
      )
    },
    monitor() {
      return mongoDatabaseTabRoute(
        '/projects/$projectId/databases/mongo/$databaseId/monitor' as const,
        base,
      )
    },
    backups() {
      return mongoDatabaseTabRoute(
        '/projects/$projectId/databases/mongo/$databaseId/backups' as const,
        base,
      )
    },
    connections() {
      return mongoDatabaseTabRoute(
        '/projects/$projectId/databases/mongo/$databaseId/connections' as const,
        base,
      )
    },
    settings() {
      return mongoDatabaseTabRoute(
        '/projects/$projectId/databases/mongo/$databaseId/settings' as const,
        base,
      )
    },
    computeSettings() {
      return mongoDatabaseTabRoute(
        '/projects/$projectId/databases/mongo/$databaseId/settings/compute' as const,
        base,
      )
    },
  }
}

export function mongoDatabaseHome(params: MongoNavParams) {
  if (!params.collectionId || params.collectionId === '-') {
    return mongoNav(params).root()
  }
  return mongoNav(params)
    .collection({ collectionId: params.collectionId })
    .documents()
}

const MONGO_DATABASE_TAB_SEGMENTS: MongoDatabaseTab[] = [
  'shell',
  'performance',
  'monitor',
  'backups',
  'connections',
  'settings',
]

export function isMongoDatabaseTabSegment(
  segment: string,
): segment is MongoDatabaseTab {
  return MONGO_DATABASE_TAB_SEGMENTS.includes(segment as MongoDatabaseTab)
}

export function parseMongoDatabaseTabFromPathname(
  pathname: string,
): MongoDatabaseTab | undefined {
  const segments = pathname.split('/').filter(Boolean)
  const mongoIndex = segments.indexOf('mongo')
  if (mongoIndex === -1) return undefined
  const segment = segments[mongoIndex + 2]
  if (!segment || segment === 'collections') return undefined
  return MONGO_DATABASE_TAB_SEGMENTS.find((tab) => tab === segment)
}

export function parseMongoCollectionTabFromPathname(
  pathname: string,
): MongoCollectionTab | null {
  if (!pathname.includes('/collections/')) return null
  const last = pathname.split('/').filter(Boolean).pop() ?? ''
  return MONGO_COLLECTION_TABS.find((tab) => tab === last) ?? null
}

export function parseMongoShellRouteState(args: {
  pathname: string
  collectionId?: string
}): {
  databaseTab?: MongoDatabaseTab
  collectionTab?: MongoCollectionTab
  collectionId?: string
} {
  const collectionTab = parseMongoCollectionTabFromPathname(args.pathname)
  if (collectionTab) {
    return {
      collectionTab,
      collectionId: args.collectionId
        ? normalizeMongoCollectionRouteId(args.collectionId)
        : undefined,
    }
  }
  return { databaseTab: parseMongoDatabaseTabFromPathname(args.pathname) }
}
