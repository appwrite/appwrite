import { useCallback, useMemo, useState } from 'react'
import { Outlet, useLocation, useParams } from '@tanstack/react-router'
import {
  ServiceHeader,
  type Tab,
} from '@/components/pages/projects/$projectId/shared/ServiceHeader'
import { Badge } from '@/components/ui/badge'
import {
  MONGO_COLLECTION_TAB_LABELS,
  MONGO_COLLECTION_TABS,
  mongoNav,
  normalizeMongoCollectionRouteId,
  parseMongoCollectionTabFromPathname,
} from '@/lib/mongo-database-routes'
import { useMongoCollection } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { DatabaseTableRowsFullscreenProvider } from '../_components/DatabaseTableRowsFullscreenContext'
import {
  MongoCollectionHeaderSlotProvider,
  type MongoCollectionHeaderSlotProps,
} from './_components/MongoCollectionHeaderSlotContext'

/** A collection's header and tabs, around the tab's page. */
export function MongoCollectionLayout() {
  const t = useT()
  const { projectId, databaseId, collectionId } = useParams({
    strict: false,
  }) as {
    projectId: string
    databaseId: string
    collectionId: string
  }
  const collectionName = normalizeMongoCollectionRouteId(collectionId)
  const { pathname } = useLocation()
  const activeTab = parseMongoCollectionTabFromPathname(pathname) ?? 'documents'
  const { collection } = useMongoCollection(
    projectId,
    databaseId,
    collectionName,
  )

  const [headerSlot, setHeaderSlotState] =
    useState<MongoCollectionHeaderSlotProps>({})
  const setHeaderSlot = useCallback((next: MongoCollectionHeaderSlotProps) => {
    setHeaderSlotState((prev) => {
      const keys = new Set([...Object.keys(prev), ...Object.keys(next)]) as Set<
        keyof MongoCollectionHeaderSlotProps
      >
      for (const key of keys) {
        if (prev[key] !== next[key]) return next
      }
      return prev
    })
  }, [])

  const tabs: Tab[] = useMemo(() => {
    const nav = mongoNav({ projectId, databaseId }).collection({
      collectionId: collectionName,
    })
    return MONGO_COLLECTION_TABS.filter(
      // Views have no indexes or validation of their own, and MongoDB
      // rejects validation rules on a time series collection.
      (tab) =>
        !(
          (collection?.type === 'view' &&
            (tab === 'indexes' || tab === 'validation')) ||
          (collection?.type === 'timeseries' && tab === 'validation')
        ),
    ).map((tab) => ({
      id: tab,
      label: t(MONGO_COLLECTION_TAB_LABELS[tab]),
      ...nav.tab(tab),
    }))
  }, [collection?.type, collectionName, databaseId, projectId, t])

  const typeBadge =
    collection?.type === 'view'
      ? t('View')
      : collection?.type === 'timeseries'
        ? t('Time series')
        : collection?.options.capped === true
          ? t('Capped')
          : collection?.options.clusteredIndex
            ? t('Clustered')
            : null

  return (
    <DatabaseTableRowsFullscreenProvider enabled={activeTab === 'documents'}>
      <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <div className="shrink-0 bg-background">
          <ServiceHeader
            title={
              <span className="inline-flex min-w-0 items-center gap-2">
                <span className="truncate">{collectionName}</span>
                {typeBadge ? (
                  <Badge variant="info" className="shrink-0 text-[10px]">
                    {typeBadge}
                  </Badge>
                ) : null}
              </span>
            }
            tabs={tabs}
            activeTab={activeTab}
            fullWidthBorder
            fullWidth
            {...headerSlot}
          />
        </div>
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
          <MongoCollectionHeaderSlotProvider setSlot={setHeaderSlot}>
            <Outlet />
          </MongoCollectionHeaderSlotProvider>
        </div>
      </div>
    </DatabaseTableRowsFullscreenProvider>
  )
}
