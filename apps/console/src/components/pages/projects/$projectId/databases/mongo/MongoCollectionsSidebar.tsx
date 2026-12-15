import { useEffect, useMemo, useState } from 'react'
import { Link, useNavigate } from '@tanstack/react-router'
import { Clock, Eye, Gauge, Layers, Plus, Terminal } from 'lucide-react'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Badge } from '@/components/ui/badge'
import {
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  SECONDARY_SIDEBAR_NAV_LINK_GRID_CLASS,
  SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS,
  secondarySidebarNavLinkClassName,
} from '@/lib/layout/secondary-sidebar-nav'
import { mongoNav, type MongoDatabaseTab } from '@/lib/mongo-database-routes'
import { useMongoCollections, useMongoDatabase } from '@/lib/react-query/hooks'
import { mongoDatabaseName } from '@/lib/react-query/hooks/mongo-databases'
import {
  DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE,
  isDedicatedDatabaseProvisioning,
} from '@/lib/databases/dedicated-database-status'
import type { MongoCollectionInfo } from '@/lib/mongo/commands'
import { useT } from '@/lib/i18n/translate'
import { DatabaseSidebarTableSearch } from '../_components/DatabaseSidebarTableSearch'
import { NativeSidebarDatabaseBar } from '../_components/NativeSidebarDatabaseBar'
import { useDatabaseTableOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { MysqlSegmentedToggle } from '../mysql/_components/MysqlSegmentedToggle'
import { MYSQL_TOP_HEADER_BAR_CLASS } from '../mysql/_components/mysql-chrome'
import { MongoDatabaseNav } from './MongoDatabaseNav'
import {
  useMongoShell,
  type MongoSidebarPanel,
} from './_components/MongoShellContext'
import {
  MongoScriptsSidebarPanel,
  MongoShellHistorySidebarPanel,
} from './_components/MongoScriptsSidebarPanels'
import { MongoCollectionContextMenu } from './_components/MongoCollectionContextMenu'
import { MongoCreateCollectionDialog } from './_components/MongoCreateCollectionDialog'

type CollectionsSort = 'name-asc' | 'name-desc' | 'type'

const SORT_OPTIONS: { value: CollectionsSort; label: string }[] = [
  { value: 'name-asc', label: 'Name (A to Z)' },
  { value: 'name-desc', label: 'Name (Z to A)' },
  { value: 'type', label: 'Type' },
]

const TYPE_ORDER: Record<MongoCollectionInfo['type'], number> = {
  collection: 0,
  timeseries: 1,
  view: 2,
}

function CollectionIcon({ type }: { type: MongoCollectionInfo['type'] }) {
  const Icon = type === 'view' ? Eye : type === 'timeseries' ? Clock : Layers
  return <Icon className="h-3.5 w-3.5 shrink-0" />
}

function toolLinkClass(active: boolean) {
  return cn(
    secondarySidebarNavLinkClassName(active, 'transition-colors duration-150'),
    SECONDARY_SIDEBAR_NAV_LINK_GRID_CLASS,
    'gap-1.5 text-[12px]',
  )
}

export function MongoCollectionsSidebar({
  projectId,
  databaseId,
  selectedCollection,
  databaseTab,
}: {
  projectId: string
  databaseId: string
  selectedCollection?: string
  databaseTab?: MongoDatabaseTab
}) {
  const t = useT()
  const navigate = useNavigate()
  const { panel, setPanel } = useMongoShell()
  const { database } = useMongoDatabase(projectId, databaseId)
  const provisioning = isDedicatedDatabaseProvisioning(database?.status)
  const { canWrite, writeTooltip } = useDatabaseTableOperationsAccess({
    permissionDeniedTooltip: t(
      "You don't have permission to create collections.",
    ),
  })
  const {
    data: collections,
    isLoading,
    isFetching,
    error,
    refetch,
  } = useMongoCollections(provisioning ? null : projectId, databaseId)
  const [search, setSearch] = useState('')
  const [sort, setSort] = useState<CollectionsSort>('name-asc')

  // Opening a collection, from the shell's output say, shows the collections again.
  useEffect(() => {
    if (selectedCollection) setPanel('collections')
  }, [selectedCollection, setPanel])
  const [createOpen, setCreateOpen] = useState(false)
  const nav = mongoNav({ projectId, databaseId })
  const databaseName = mongoDatabaseName(database)

  const shown = useMemo(() => {
    const query = search.trim().toLowerCase()
    const list = (collections ?? []).filter(
      (collection) => !query || collection.name.toLowerCase().includes(query),
    )
    return [...list].sort((a, b) => {
      if (sort === 'type') {
        return (
          TYPE_ORDER[a.type] - TYPE_ORDER[b.type] ||
          a.name.localeCompare(b.name)
        )
      }
      const order = a.name.localeCompare(b.name)
      return sort === 'name-desc' ? -order : order
    })
  }, [collections, search, sort])

  const createDisabledReason = provisioning
    ? t(DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE)
    : !canWrite
      ? (writeTooltip ?? t("You don't have permission to create collections."))
      : undefined

  const tools = [
    {
      key: 'shell',
      link: nav.shell(),
      active: databaseTab === 'shell',
      icon: Terminal,
      label: t('Shell'),
    },
    {
      key: 'performance',
      link: nav.performance(),
      active: databaseTab === 'performance',
      icon: Gauge,
      label: t('Performance'),
    },
  ] as const

  return (
    <aside className="flex h-full min-h-0 w-full flex-col bg-muted/20">
      <NativeSidebarDatabaseBar
        projectId={projectId}
        databaseId={databaseId}
        databaseName={database?.name ?? databaseId}
        nativeEngine="mongodb"
      />
      <MysqlSegmentedToggle
        variant="bar"
        className={MYSQL_TOP_HEADER_BAR_CLASS}
        value={panel}
        onValueChange={(value) => setPanel(value as MongoSidebarPanel)}
        ariaLabel={t('Sidebar panel')}
        options={[
          { value: 'collections', label: t('Data') },
          { value: 'scripts', label: t('Scripts') },
          { value: 'history', label: t('History') },
        ]}
      />
      {panel === 'scripts' ? (
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden p-2">
          <MongoScriptsSidebarPanel
            projectId={projectId}
            databaseId={databaseId}
          />
        </div>
      ) : panel === 'history' ? (
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden p-2">
          <MongoShellHistorySidebarPanel databaseId={databaseId} />
        </div>
      ) : (
        <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden p-2">
          <div className="flex min-w-0 shrink-0 items-center gap-2">
            <DatabaseSidebarTableSearch
              value={search}
              onChange={setSearch}
              placeholder={t('Search collections...')}
              ariaLabel={t('Search collections...')}
              disabled={provisioning}
              isFetching={isFetching}
              onRefresh={() => void refetch()}
              sortAriaLabel={t('Sort collections')}
              sortDisabled={provisioning}
              sortMenu={
                <DropdownMenuContent align="end" className="w-56">
                  <DropdownMenuLabel className="text-[11px] font-medium tracking-wider text-muted-foreground uppercase">
                    {t('Sort collections')}
                  </DropdownMenuLabel>
                  <DropdownMenuSeparator />
                  <DropdownMenuRadioGroup
                    value={sort}
                    onValueChange={(value) => setSort(value as CollectionsSort)}
                  >
                    {SORT_OPTIONS.map((option) => (
                      <DropdownMenuRadioItem
                        key={option.value}
                        value={option.value}
                      >
                        {t(option.label)}
                      </DropdownMenuRadioItem>
                    ))}
                  </DropdownMenuRadioGroup>
                </DropdownMenuContent>
              }
            />
            <TooltipProvider delayDuration={0}>
              <Tooltip>
                <TooltipTrigger asChild>
                  <span className="inline-flex">
                    <Button
                      type="button"
                      variant="outline"
                      size="icon"
                      className="h-8 w-8 shrink-0"
                      aria-label={t('Create collection')}
                      onClick={() => setCreateOpen(true)}
                      disabled={Boolean(createDisabledReason)}
                    >
                      <Plus className="h-3.5 w-3.5" />
                    </Button>
                  </span>
                </TooltipTrigger>
                <TooltipContent side="top" className="text-xs">
                  {createDisabledReason ?? t('Create collection')}
                </TooltipContent>
              </Tooltip>
            </TooltipProvider>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">
            {provisioning ? (
              <p className="px-2 py-3 text-[12px] text-muted-foreground">
                {t('Collections appear once the database is ready.')}
              </p>
            ) : isLoading && !collections ? (
              <p className="px-2 py-3 text-[12px] text-muted-foreground">
                {t('Loading collections…')}
              </p>
            ) : error && !collections ? (
              <p className="px-2 py-3 text-[12px] text-muted-foreground">
                {t('Collections could not be loaded.')}
              </p>
            ) : shown.length > 0 ? (
              <div>
                {shown.map((collection) => (
                  <MongoCollectionContextMenu
                    key={collection.name}
                    projectId={projectId}
                    databaseId={databaseId}
                    databaseName={databaseName}
                    collection={collection.name}
                    type={collection.type}
                  >
                    <Link
                      {...nav
                        .collection({ collectionId: collection.name })
                        .documents()}
                      preload="intent"
                      className={cn(
                        'flex w-full cursor-pointer items-center gap-2.5 rounded-md px-2.5 py-1.5 text-start transition-colors',
                        selectedCollection === collection.name
                          ? 'bg-accent text-foreground'
                          : 'text-muted-foreground hover:bg-accent/50 hover:text-foreground',
                      )}
                    >
                      <CollectionIcon type={collection.type} />
                      <span className="min-w-0 flex-1 truncate text-[13px] font-medium">
                        {collection.name}
                      </span>
                      {collection.type === 'timeseries' ? (
                        <Badge variant="info" className="shrink-0 text-[10px]">
                          {t('Time series')}
                        </Badge>
                      ) : collection.type === 'view' ? (
                        <Badge variant="info" className="shrink-0 text-[10px]">
                          {t('View')}
                        </Badge>
                      ) : collection.options.capped === true ? (
                        <Badge variant="info" className="shrink-0 text-[10px]">
                          {t('Capped')}
                        </Badge>
                      ) : null}
                    </Link>
                  </MongoCollectionContextMenu>
                ))}
              </div>
            ) : (
              <p className="px-2 py-3 text-[12px] text-muted-foreground">
                {search.trim()
                  ? t('No collections match your search.')
                  : t(
                      'No collections yet. Create one, or insert a document from the shell.',
                    )}
              </p>
            )}
          </div>
          <div
            className="-mx-2 h-px shrink-0 bg-border"
            role="separator"
            aria-hidden
          />
          <ul
            className="m-0 flex w-full shrink-0 list-none flex-col gap-1 p-0"
            aria-label={t('Database tools')}
          >
            {tools.map(({ key, link, active, icon: Icon, label }) => (
              <li key={key} className="w-full min-w-0">
                <Link {...link} className={toolLinkClass(active)}>
                  <Icon className="h-3.5 w-3.5 shrink-0" />
                  <span className={SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS}>
                    {label}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </div>
      )}
      <MongoDatabaseNav
        projectId={projectId}
        databaseId={databaseId}
        activeTab={databaseTab}
      />
      <MongoCreateCollectionDialog
        open={createOpen}
        onOpenChange={setCreateOpen}
        projectId={projectId}
        databaseId={databaseId}
        onCreated={(name) =>
          void navigate(nav.collection({ collectionId: name }).documents())
        }
      />
    </aside>
  )
}
