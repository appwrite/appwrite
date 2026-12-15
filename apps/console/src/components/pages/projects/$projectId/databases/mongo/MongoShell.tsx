import { useCallback, useState, type ReactNode } from 'react'
import { useLocation, useParams } from '@tanstack/react-router'
import { AlertCircle } from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useMongoDatabase } from '@/lib/react-query/hooks'
import { useMediaMinWidth } from '@/hooks/use-media-min-width'
import {
  mongoNav,
  parseMongoShellRouteState,
  type MongoDatabaseTab,
} from '@/lib/mongo-database-routes'
import { useT } from '@/lib/i18n/translate'
import { TableViewResizableLayout } from '../_components/TableViewResizableLayout'
import { DedicatedDatabaseStatusHeaderAlert } from '../_components/DedicatedDatabaseStatusHeaderAlert'
import { DedicatedDatabaseSafeguardsBanner } from '../_components/DedicatedDatabaseSafeguardsBanner'
import { DatabaseOperationsLockProvider } from '../_components/DatabaseOperationsLockContext'
import { NativeSidebarDatabaseBar } from '../_components/NativeSidebarDatabaseBar'
import { useRedirectIfDedicatedDatabaseProvisioning } from '../_components/useRedirectIfDedicatedDatabaseProvisioning'
import { MongoConnectDialogProvider } from './_components/MongoConnectDialogContext'
import { MongoDatabaseHeader } from './_components/MongoDatabaseHeader'
import {
  MongoDatabaseHeaderSlotProvider,
  type MongoDatabaseHeaderSlotProps,
} from './_components/MongoDatabaseHeaderSlotContext'
import { MongoCollectionsSidebar } from './MongoCollectionsSidebar'
import { MongoShellProvider } from './_components/MongoShellContext'

/** Database chrome: status banners, the collections sidebar and the page. */
export function MongoShell({ children }: { children: ReactNode }) {
  const t = useT()
  const { projectId, databaseId, collectionId } = useParams({
    strict: false,
  }) as {
    projectId: string
    databaseId: string
    collectionId?: string
  }
  const { pathname } = useLocation()
  const { databaseTab, collectionId: routeCollection } =
    parseMongoShellRouteState({
      pathname,
      collectionId,
    })
  const { database, isLoading, error } = useMongoDatabase(projectId, databaseId)
  const showDesktopSidebar = useMediaMinWidth(1024)

  if (isLoading && !database) {
    return (
      <div className="flex flex-1 items-center justify-center py-16 text-[13px] text-muted-foreground">
        {t('Loading database...')}
      </div>
    )
  }

  if (!database) {
    return (
      <div className="mx-auto w-full max-w-7xl px-4 py-12 sm:px-6">
        <Alert variant="destructive">
          <AlertCircle className="h-4 w-4" />
          <AlertTitle>{t('Database not found')}</AlertTitle>
          <AlertDescription className="text-[13px]">
            {error
              ? getErrorMessage(error)
              : t('This dedicated database could not be loaded.')}
          </AlertDescription>
        </Alert>
      </div>
    )
  }

  return (
    <MongoConnectDialogProvider projectId={projectId} databaseId={databaseId}>
      <DatabaseOperationsLockProvider status={database.status}>
        <MongoShellProvider projectId={projectId} databaseId={databaseId}>
          <MongoShellLayout
            projectId={projectId}
            databaseId={databaseId}
            collection={routeCollection}
            databaseTab={databaseTab}
            database={database}
            showDesktopSidebar={showDesktopSidebar}
          >
            {children}
          </MongoShellLayout>
        </MongoShellProvider>
      </DatabaseOperationsLockProvider>
    </MongoConnectDialogProvider>
  )
}

function MongoShellLayout({
  projectId,
  databaseId,
  collection,
  databaseTab,
  database,
  showDesktopSidebar,
  children,
}: {
  projectId: string
  databaseId: string
  collection?: string
  databaseTab?: MongoDatabaseTab
  database: NonNullable<ReturnType<typeof useMongoDatabase>['database']>
  showDesktopSidebar: boolean
  children: ReactNode
}) {
  useRedirectIfDedicatedDatabaseProvisioning(
    database.status,
    mongoNav({ projectId, databaseId }).shell(),
  )
  const [headerSlot, setHeaderSlotState] =
    useState<MongoDatabaseHeaderSlotProps>({})
  const setHeaderSlot = useCallback((next: MongoDatabaseHeaderSlotProps) => {
    setHeaderSlotState((prev) => {
      const keys = new Set([...Object.keys(prev), ...Object.keys(next)]) as Set<
        keyof MongoDatabaseHeaderSlotProps
      >
      for (const key of keys) {
        if (prev[key] !== next[key]) return next
      }
      return prev
    })
  }, [])

  const mainPanel = (
    <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
      {!showDesktopSidebar ? (
        <NativeSidebarDatabaseBar
          projectId={projectId}
          databaseId={databaseId}
          databaseName={database.name}
          nativeEngine="mongodb"
        />
      ) : null}
      {databaseTab && databaseTab !== 'shell' ? (
        <div className="shrink-0 bg-background">
          <MongoDatabaseHeader databaseTab={databaseTab} {...headerSlot} />
        </div>
      ) : null}
      <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
        <MongoDatabaseHeaderSlotProvider setSlot={setHeaderSlot}>
          {children}
        </MongoDatabaseHeaderSlotProvider>
      </div>
    </div>
  )

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col overflow-hidden">
      <DedicatedDatabaseStatusHeaderAlert status={database.status} />
      <DedicatedDatabaseSafeguardsBanner
        projectId={projectId}
        databaseId={databaseId}
        database={database}
        engine="mongodb"
      />
      {showDesktopSidebar ? (
        <TableViewResizableLayout
          className="min-h-0 flex-1"
          sidebar={
            <MongoCollectionsSidebar
              projectId={projectId}
              databaseId={databaseId}
              selectedCollection={databaseTab ? undefined : collection}
              databaseTab={databaseTab}
            />
          }
        >
          {mainPanel}
        </TableViewResizableLayout>
      ) : (
        mainPanel
      )}
    </div>
  )
}
