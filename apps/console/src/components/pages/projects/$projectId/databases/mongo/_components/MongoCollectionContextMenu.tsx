import { useMemo, useState, type ReactNode } from 'react'
import { useNavigate } from '@tanstack/react-router'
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
import { ConfirmNameDialog } from '@/components/global/shared/ConfirmNameDialog'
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

function MenuIcon({ icon: Icon }: { icon: typeof FileText }) {
  return (
    <span className="flex h-4 w-4 shrink-0 items-center justify-center">
      <Icon className="size-4" />
    </span>
  )
}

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
  const { canWrite } = useDatabaseTableOperationsAccess()
  const dropCollection = useDropMongoCollection(projectId, databaseId)
  const [dropOpen, setDropOpen] = useState(false)
  const nav = useMemo(
    () =>
      mongoNav({ projectId, databaseId }).collection({
        collectionId: collection,
      }),
    [collection, databaseId, projectId],
  )
  // Views have no indexes or validation of their own.
  const tabs = COLLECTION_TABS.filter(
    (item) =>
      type !== 'view' || (item.tab !== 'indexes' && item.tab !== 'validation'),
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
      toast.success(`${collection} ${t('has been deleted')}`)
      void navigate({
        ...mongoNav({ projectId, databaseId }).root(),
        replace: true,
      })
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
              <MenuIcon icon={icon} />
              {t(label)}
            </ContextMenuItem>
          ))}
          <ContextMenuSeparator />
          <ContextMenuSub>
            <ContextMenuSubTrigger>
              <MenuIcon icon={Copy} />
              {t('Copy')}
            </ContextMenuSubTrigger>
            <ContextMenuSubContent>
              <ContextMenuItem
                onSelect={() =>
                  void copy(collection, t('Name copied to clipboard'))
                }
              >
                <MenuIcon icon={Copy} />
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
                <MenuIcon icon={Braces} />
                {t('Copy namespace')}
              </ContextMenuItem>
              <ContextMenuItem
                onSelect={() => void copy(href, t('Link copied to clipboard'))}
              >
                <MenuIcon icon={Link2} />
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
            <MenuIcon icon={Terminal} />
            {t('Open in shell')}
          </ContextMenuItem>
          <ContextMenuSeparator />
          <ContextMenuItem
            onSelect={() => window.open(href, '_blank', 'noopener,noreferrer')}
          >
            <MenuIcon icon={ExternalLink} />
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
            <MenuIcon icon={Square} />
            {t('Open in new window')}
          </ContextMenuItem>
          {canWrite ? (
            <>
              <ContextMenuSeparator />
              <ContextMenuItem
                onSelect={() =>
                  openDialogAfterOverlayCloses(() => setDropOpen(true))
                }
              >
                <MenuIcon icon={Trash2} />
                {t('Delete')}
              </ContextMenuItem>
            </>
          ) : null}
        </ContextMenuContent>
      </ContextMenu>

      <ConfirmNameDialog
        open={dropOpen}
        onOpenChange={setDropOpen}
        title={type === 'view' ? t('Delete view') : t('Delete collection')}
        description={
          <>
            {t('Are you sure you want to delete')} <strong>{collection}</strong>
            ?{' '}
            {type === 'view'
              ? t('The documents it reads stay in their source collection.')
              : t(
                  'All documents and indexes will be permanently removed. This action cannot be undone.',
                )}
          </>
        }
        confirmValue={collection}
        confirmPlaceholder={collection}
        confirmLabel={t('Delete')}
        onConfirm={() => void handleDrop()}
        isConfirming={dropCollection.isPending}
      />
    </>
  )
}
