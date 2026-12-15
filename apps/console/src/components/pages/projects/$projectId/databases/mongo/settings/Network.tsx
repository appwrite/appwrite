import {
  SettingsCardsList,
  type SettingsCardItem,
} from '@/components/global/shared/settings-search/SettingsCardsList'
import { MongoDatabaseNetworkCard } from './_components/MongoDatabaseConfigSettings'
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
      id: 'network',
      search: {
        title: 'Network',
        keywords: [
          'ip',
          'allowlist',
          'cidr',
          'idle',
          'timeout',
          'maxidletimems',
        ],
      },
      node: <MongoDatabaseNetworkCard {...cardProps} />,
    },
  ]

  return <SettingsCardsList cards={cards} />
}
