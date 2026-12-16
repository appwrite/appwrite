import {
  SettingsCardsList,
  type SettingsCardItem,
} from '@/components/global/shared/settings-search/SettingsCardsList'
import { useScrollToCard } from '@/hooks/use-scroll-to-card'
import { MongoDatabaseComputeTierCard } from './_components/MongoDatabaseGeneralSettings'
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
  useScrollToCard()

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
      id: 'compute-tier',
      search: {
        title: 'Compute tier',
        keywords: [
          'tier',
          'cpu',
          'memory',
          'upgrade',
          'specification',
          'price',
        ],
      },
      node: <MongoDatabaseComputeTierCard {...cardProps} />,
    },
  ]

  return <SettingsCardsList cards={cards} />
}
