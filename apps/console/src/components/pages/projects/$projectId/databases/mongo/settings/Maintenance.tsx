import {
  SettingsCardsList,
  type SettingsCardItem,
} from '@/components/global/shared/settings-search/SettingsCardsList'
import { MongoDatabaseMaintenanceCard } from './_components/MongoDatabaseMaintenanceCard'
import { useMongoDatabaseSettingsPage } from './useMongoDatabaseSettingsPage'
import { MongoSettingsLoading } from './MongoSettingsLoading'

export function View() {
  const { projectId, databaseId, database, canWrite, writeReason, isLoading } =
    useMongoDatabaseSettingsPage()

  if (isLoading) return <MongoSettingsLoading />
  if (!database) return null

  const cardProps = { projectId, databaseId, database, canWrite, writeReason }

  const cards: SettingsCardItem[] = [
    {
      id: 'maintenance',
      search: {
        title: 'Maintenance window',
        keywords: [
          'window',
          'utc',
          'day',
          'hour',
          'upgrade',
          'weekly',
          'am',
          'pm',
        ],
      },
      node: <MongoDatabaseMaintenanceCard {...cardProps} />,
    },
  ]

  return <SettingsCardsList cards={cards} />
}
