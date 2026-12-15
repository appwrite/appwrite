import {
  SettingsCardsList,
  type SettingsCardItem,
} from '@/components/global/shared/settings-search/SettingsCardsList'
import {
  MongoDatabaseReplicaSetCard,
  MongoDatabaseWriteConcernCard,
} from './_components/MongoDatabaseConfigSettings'
import { MongoDatabasePrimaryCard } from './_components/MongoDatabasePrimaryCard'
import { useMongoDatabaseSettingsPage } from './useMongoDatabaseSettingsPage'
import { MongoSettingsLoading } from './MongoSettingsLoading'
import { MongoSettingsError } from './MongoSettingsError'

export function View() {
  const {
    projectId,
    databaseId,
    database,
    canWrite,
    writeReason,
    isLoading,
    loadError,
    retrying,
    retry,
  } = useMongoDatabaseSettingsPage()

  if (isLoading) return <MongoSettingsLoading />
  if (!database) {
    return (
      <MongoSettingsError
        error={loadError}
        retrying={retrying}
        onRetry={retry}
      />
    )
  }

  const cardProps = { projectId, databaseId, database, canWrite, writeReason }

  const cards: SettingsCardItem[] = [
    {
      id: 'replica-set',
      search: {
        title: 'Replica set',
        keywords: [
          'replica',
          'replicas',
          'secondary',
          'secondaries',
          'members',
          'topology',
        ],
      },
      node: <MongoDatabaseReplicaSetCard {...cardProps} />,
    },
    ...(database.replicas && database.replicas > 0
      ? [
          {
            id: 'primary',
            search: {
              title: 'Primary member',
              keywords: [
                'primary',
                'failover',
                'election',
                'step down',
                'promote',
              ],
            },
            node: <MongoDatabasePrimaryCard {...cardProps} />,
          } satisfies SettingsCardItem,
        ]
      : []),
    {
      id: 'write-concern',
      search: {
        title: 'Write concern',
        keywords: [
          'write concern',
          'majority',
          'sync',
          'async',
          'quorum',
          'acknowledge',
        ],
      },
      node: <MongoDatabaseWriteConcernCard {...cardProps} />,
    },
  ]

  return <SettingsCardsList cards={cards} />
}
