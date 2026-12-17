import {
  SettingsCardsList,
  type SettingsCardItem,
} from '@/components/global/shared/settings-search/SettingsCardsList'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { dedicatedDatabaseSourceFromEngine } from '@/lib/databases/dedicated-database-source'
import { DedicatedDatabasePitrRestoreCard } from '../../_components/RestorePitr'
import { MongoDatabasePitrCard } from './_components/MongoDatabaseConfigSettings'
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
  const { features } = useConsoleProfile()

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
      id: 'pitr',
      search: {
        title: 'Point-in-time recovery (PITR)',
        keywords: [
          'pitr',
          'retention',
          'restore',
          'recovery',
          'oplog',
          'point in time',
        ],
      },
      node: <MongoDatabasePitrCard {...cardProps} />,
    },
    ...(features.databasePitrRestore
      ? [
          {
            id: 'pitr-restore',
            search: {
              title: 'Restore to a point in time',
              keywords: [
                'pitr',
                'restore',
                'recovery',
                'point in time',
                'timestamp',
              ],
            },
            node: (
              <DedicatedDatabasePitrRestoreCard
                projectId={projectId}
                databaseId={databaseId}
                database={database}
                canWrite={canWrite}
                source={dedicatedDatabaseSourceFromEngine('mongodb')}
              />
            ),
          } satisfies SettingsCardItem,
        ]
      : []),
  ]

  return <SettingsCardsList cards={cards} />
}
