import {
  SettingsCardsList,
  type SettingsCardItem,
} from '@/components/global/shared/settings-search/SettingsCardsList'
import { MongoDatabaseDangerZoneCard } from './_components/MongoDatabaseDangerZoneCard'
import {
  MongoDatabaseDetailsCard,
  MongoDatabaseNameCard,
  MongoDatabaseVersionCard,
} from './_components/MongoDatabaseGeneralSettings'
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
    permissionCanWrite,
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
      id: 'name',
      search: {
        title: 'Name',
        keywords: ['rename', 'display', 'database name'],
      },
      node: <MongoDatabaseNameCard {...cardProps} />,
    },
    {
      id: 'details',
      search: {
        title: 'Details',
        keywords: [
          'id',
          'endpoint',
          'host',
          'port',
          'created',
          'updated',
          'status',
          'paused',
        ],
      },
      node: <MongoDatabaseDetailsCard {...cardProps} />,
    },
    {
      id: 'version',
      search: {
        title: 'Version',
        keywords: [
          'version',
          'upgrade',
          'mongodb',
          'feature compatibility',
          'fcv',
        ],
      },
      node: <MongoDatabaseVersionCard {...cardProps} />,
    },
    {
      id: 'delete',
      search: {
        title: 'Delete database',
        keywords: ['delete', 'remove', 'destroy', 'danger'],
      },
      node: (
        <MongoDatabaseDangerZoneCard
          projectId={projectId}
          database={database}
          // Keep delete available when operations are locked (e.g. failed create).
          canWrite={permissionCanWrite}
        />
      ),
    },
  ]

  return <SettingsCardsList cards={cards} />
}
