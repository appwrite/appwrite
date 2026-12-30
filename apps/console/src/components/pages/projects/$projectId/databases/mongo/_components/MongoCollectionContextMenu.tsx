import { useMemo, useState, type ReactNode } from 'react'
import { useNavigate, useParams } from '@tanstack/react-router'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import {
  Braces,
  Copy,
  ExternalLink,
  FileText,
  Key,
  Link2,
  ListTree,
  Settings,
  ShieldCheck,
  Square,
  Terminal,
  Trash2,
  Workflow,
} from 'lucide-react'
import { toast } from 'sonner'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { ConfirmNameDialog } from '@/components/global/shared/ConfirmNameDialog'
import { ContextMenuIcon } from '@/components/global/shared/ContextMenuIcon'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  openDialogAfterOverlayCloses,
  closeDialogBeforeOverlayUnmount,
} from '@/lib/utils/overlay-lock'
import { mongoNav, type MongoCollectionTab } from '@/lib/mongo-database-routes'
import { useDropMongoCollection } from '@/lib/react-query/hooks'
import type { MongoCollectionType } from '@/lib/mongo/commands'
import { useDatabaseTableOperationsAccess } from '../../_components/DatabaseOperationsLockContext'
import { useT } from '@/lib/i18n/translate'

const COLLECTION_TABS: {
  tab: MongoCollectionTab
  label: string
  icon: typeof FileText
}[] = [
  { tab: 'documents', label: 'Documents', icon: FileText },
  { tab: 'aggregations', label: 'Aggregations', icon: Workflow },
  { tab: 'schema', label: 'Schema', icon: ListTree },
  { tab: 'indexes', label: 'Indexes', icon: Key },
  { tab: 'validation', label: 'Validation', icon: ShieldCheck },
  { tab: 'settings', label: 'Settings', icon: Settings },
]

export function MongoCollectionContextMenu({
  projectId,
  databaseId,
  databaseName,
  collection,
  type,
  children,
}: {
  projectId: string
  databaseId: string
  databaseName: string
  collection: string
  type: MongoCollectionType
  children: ReactNode
}) {
  const t = useT()
  const navigate = useNavigate()
  const { collectionId: openCollection } = useParams({ strict: false })
  const isView = type === 'view'
  const { canWrite, writeTooltip } = useDatabaseTableOperationsAccess({
    permissionDeniedTooltip: t(
      "You don't have permission to change this collection.",
    ),
  })
  const dropCollection = useDropMongoCollection(projectId, databaseId)
  const [dropOpen, setDropOpen] = useState(false)
  const nav = useMemo(
    () =>
      mongoNav({ projectId, databaseId }).collection({
        collectionId: collection,
      }),
    [collection, databaseId, projectId],
  )
  // Views have no indexes or validation of their own, and MongoDB rejects
  // validators on time series collections.
  const tabs = COLLECTION_TABS.filter(
    (item) =>
      !(isView && item.tab === 'indexes') &&
      !((isView || type === 'timeseries') && item.tab === 'validation'),
  )

  const href = `${window.location.origin}/projects/${projectId}/databases/mongo/${databaseId}/collections/${encodeURIComponent(collection)}/documents`

  const copy = async (value: string, message: string) => {
    try {
      await navigator.clipboard.writeText(value)
      toast.success(message)
    } catch {
      toast.error(t('Failed to copy'))
    }
  }

  const handleDrop = async () => {
    try {
      await dropCollection.mutateAsync(collection)
      closeDialogBeforeOverlayUnmount(() => setDropOpen(false))
      toast.success(isView ? t('View deleted') : t('Collection deleted'))
      // Leave the page only when it shows the collection that was deleted.
      if (openCollection === collection) {
        void navigate({
          ...mongoNav({ projectId, databaseId }).root(),
          replace: true,
        })
      }
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to delete collection')))
    }
  }

  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
        <ContextMenuContent className="w-56">
          {tabs.map(({ tab, label, icon }) => (
            <ContextMenuItem
              key={tab}
              onSelect={() => void navigate(nav.tab(tab))}
            >
              <ContextMenuIcon icon={icon} />
              {t(label)}
            </ContextMenuItem>
          ))}
          <ContextMenuSeparator />
          <ContextMenuSub>
            <ContextMenuSubTrigger>
              <ContextMenuIcon icon={Copy} />
              {t('Copy')}
            </ContextMenuSubTrigger>
            <ContextMenuSubContent>
              <ContextMenuItem
                onSelect={() =>
                  void copy(collection, t('Name copied to clipboard'))
                }
              >
                <ContextMenuIcon icon={Copy} />
                {t('Copy name')}
              </ContextMenuItem>
              <ContextMenuItem
                onSelect={() =>
                  void copy(
                    `${databaseName}.${collection}`,
                    t('Namespace copied to clipboard'),
                  )
                }
              >
                <ContextMenuIcon icon={Braces} />
                {t('Copy namespace')}
              </ContextMenuItem>
              <ContextMenuItem
                onSelect={() => void copy(href, t('Link copied to clipboard'))}
              >
                <ContextMenuIcon icon={Link2} />
                {t('Copy link')}
              </ContextMenuItem>
            </ContextMenuSubContent>
          </ContextMenuSub>
          <ContextMenuSeparator />
          <ContextMenuItem
            onSelect={() =>
              void navigate({
                ...mongoNav({ projectId, databaseId }).shell(),
                search: { collection },
              })
            }
          >
            <ContextMenuIcon icon={Terminal} />
            {t('Open in shell')}
          </ContextMenuItem>
          <ContextMenuSeparator />
          <ContextMenuItem
            onSelect={() => window.open(href, '_blank', 'noopener,noreferrer')}
          >
            <ContextMenuIcon icon={ExternalLink} />
            {t('Open in new tab')}
          </ContextMenuItem>
          <ContextMenuItem
            onSelect={() =>
              window.open(
                href,
                '_blank',
                'noopener,noreferrer,width=1200,height=800',
              )
            }
          >
            <ContextMenuIcon icon={Square} />
            {t('Open in new window')}
          </ContextMenuItem>
          <ContextMenuSeparator />
          {canWrite ? (
            <ContextMenuItem
              onSelect={() =>
                openDialogAfterOverlayCloses(() => setDropOpen(true))
              }
            >
              <ContextMenuIcon icon={Trash2} />
              {t('Delete')}
            </ContextMenuItem>
          ) : (
            <Tooltip>
              <TooltipTrigger asChild>
                {/* A disabled item takes no pointer events, so the wrapper holds the tooltip. */}
                <div>
                  <ContextMenuItem disabled>
                    <ContextMenuIcon icon={Trash2} />
                    {t('Delete')}
                  </ContextMenuItem>
                </div>
              </TooltipTrigger>
              <TooltipContent side="right" className="max-w-xs text-xs">
                {writeTooltip}
              </TooltipContent>
            </Tooltip>
          )}
        </ContextMenuContent>
      </ContextMenu>

      <ConfirmNameDialog
        open={dropOpen}
        onOpenChange={setDropOpen}
        title={isView ? t('Delete view') : t('Delete collection')}
        description={
          <>
            {t('Are you sure you want to delete')} <strong>{collection}</strong>
            ?{' '}
            {isView
              ? t('The documents in its source collection stay.')
              : t('All of its documents and indexes are permanently removed.')}
          </>
        }
        confirmValue={collection}
        confirmPlaceholder={collection}
        onConfirm={() => void handleDrop()}
        isConfirming={dropCollection.isPending}
      />
    </>
  )
}
