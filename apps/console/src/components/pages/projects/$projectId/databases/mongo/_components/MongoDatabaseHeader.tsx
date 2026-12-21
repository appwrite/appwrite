import { ServiceHeader } from '@/components/pages/projects/$projectId/shared/ServiceHeader'
import {
  MONGO_DATABASE_TAB_LABELS,
  type MongoDatabaseTab,
} from '@/lib/mongo-database-routes'
import type { MongoDatabaseHeaderSlotProps } from './MongoDatabaseHeaderSlotContext'
import { useT } from '@/lib/i18n/translate'

type MongoDatabaseHeaderProps = {
  databaseTab: MongoDatabaseTab
} & MongoDatabaseHeaderSlotProps

export function MongoDatabaseHeader({
  databaseTab,
  searchPlaceholder,
  searchValue,
  onSearchChange,
  createLabel,
  onCreate,
  createDisabled,
  createDisabledTooltip,
  showRefresh,
  onRefresh,
  isRefreshing,
  filterTrigger,
}: MongoDatabaseHeaderProps) {
  const t = useT()

  return (
    <ServiceHeader
      title={t(MONGO_DATABASE_TAB_LABELS[databaseTab])}
      fullWidthBorder
      fullWidth={
        databaseTab === 'performance' ||
        databaseTab === 'monitor' ||
        databaseTab === 'connections'
      }
      searchPlaceholder={searchPlaceholder}
      searchValue={searchValue}
      onSearchChange={onSearchChange}
      createLabel={createLabel}
      onCreate={onCreate}
      createDisabled={createDisabled}
      createDisabledTooltip={createDisabledTooltip}
      showRefresh={showRefresh}
      onRefresh={onRefresh}
      isRefreshing={isRefreshing}
      filterTrigger={filterTrigger}
    />
  )
}
