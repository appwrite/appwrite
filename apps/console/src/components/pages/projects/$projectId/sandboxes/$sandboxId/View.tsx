import { useEffect, useRef, useState } from 'react'
import { useNavigate, useParams } from '@tanstack/react-router'
import {
  AlertCircle,
  ArrowLeft,
  Copy,
  GitFork,
  Loader2,
  Play,
  Square,
  Trash2,
} from 'lucide-react'
import { toast } from 'sonner'
import { ID } from '@appwrite.io/console'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import type { Sandbox } from '@/lib/appwrite/sandboxes'
import { canWriteSandboxes } from '@/lib/console-access-checks'
import {
  useDeleteSandbox,
  useForkSandbox,
  useOrganizationScopes,
  useProject,
  useSandbox,
  useSandboxPorts,
  useUpdateSandboxStatus,
} from '@/lib/react-query/hooks'
import { getActiveLanguage } from '@/lib/i18n/active-language'
import { useT } from '@/lib/i18n/translate'
import { formatDecimalBytes } from '@/lib/utils/byte-display-unit'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { Files } from '../_components/Files'
import { Ports } from '../_components/Ports'
import { SandboxState } from '../_components/SandboxState'
import { Terminals } from '../_components/Terminals'
import { ForkSandbox } from '../ForkSandbox'
import { SandboxStatusBadge } from '../SandboxStatusBadge'
import { ImageAvatar } from '../ImageAvatar'
import { imageName, specificationName } from '../View'

interface ViewProps {
  initialSandbox?: Sandbox
}

/**
 * A sandbox as a workspace: terminals fill the page, with previews, files and
 * details beside them. While the sandbox is not ready, the terminal area says
 * what it is doing instead.
 */
export function View({ initialSandbox }: ViewProps = {}) {
  const t = useT()
  const navigate = useNavigate()
  const { projectId, sandboxId } = useParams({ strict: false }) as {
    projectId: string
    sandboxId: string
  }
  const { sandbox: sandboxFromHook, isLoading } = useSandbox(
    projectId,
    sandboxId,
  )
  const sandbox = sandboxFromHook ?? initialSandbox ?? null

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteSandboxes(access, features)

  const [panel, setPanel] = useState('previews')
  const [deleteOpen, setDeleteOpen] = useState(false)
  const deleteMutation = useDeleteSandbox(projectId)
  const [stopOpen, setStopOpen] = useState(false)
  const statusMutation = useUpdateSandboxStatus(projectId)
  const [forkOpen, setForkOpen] = useState(false)
  const forkMutation = useForkSandbox(projectId)
  const ready = sandbox?.status === 'ready'
  // A fork copies saved files: a running sandbox saves first, a stopped one already has.
  const forkable = ready || sandbox?.status === 'stopped'

  const backToList = () =>
    navigate({ to: '/projects/$projectId/sandboxes', params: { projectId } })

  const handleDelete = async () => {
    try {
      await deleteMutation.mutateAsync(sandboxId)
      toast.success(t('Sandbox deleted'))
      setDeleteOpen(false)
      backToList()
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  const handleStatus = async (status: 'stopped' | 'ready') => {
    try {
      await statusMutation.mutateAsync({ sandboxId, status })
      toast.success(
        status === 'stopped' ? t('Sandbox stopped') : t('Sandbox started'),
      )
      setStopOpen(false)
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  const handleFork = async (forkId: string | undefined) => {
    try {
      const fork = await forkMutation.mutateAsync({
        sandboxId,
        forkId: forkId || ID.unique(),
      })
      toast.success(t('Sandbox forked'))
      setForkOpen(false)
      navigate({
        to: '/projects/$projectId/sandboxes/$sandboxId',
        params: { projectId, sandboxId: fork.$id },
      })
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  if (!sandbox) {
    if (isLoading) return null
    return (
      <div className="flex items-center justify-center p-6 py-16">
        <EmptyState
          icon={AlertCircle}
          title={t('Sandbox not found')}
          description={t(
            'This sandbox may have been deleted, or it was idle long enough to be deleted.',
          )}
          variant="card"
          iconSize="md"
        />
      </div>
    )
  }

  return (
    <div className="flex flex-col lg:h-full lg:min-h-0">
      <header className="flex shrink-0 flex-wrap items-center gap-3 border-b border-border px-4 py-3 sm:px-6">
        <Button
          variant="ghost"
          size="sm"
          className="h-8 w-8 p-0"
          aria-label={t('Back to sandboxes')}
          onClick={backToList}
        >
          <ArrowLeft className="h-4 w-4" />
        </Button>
        <ImageAvatar image={sandbox.image} />
        <div className="flex min-w-0 flex-col">
          <h1 className="truncate font-mono text-[15px] font-semibold text-foreground">
            {sandbox.$id}
          </h1>
          <p className="truncate text-[12px] text-muted-foreground">
            {imageName(sandbox.image)} ·{' '}
            {specificationName(sandbox.specification)}
          </p>
        </div>
        <SandboxStatusBadge status={sandbox.status} />
        <div className="ms-auto flex items-center gap-2">
          {sandbox.status === 'stopped' ? (
            <Button
              size="sm"
              className="h-8 text-[13px]"
              disabled={!canWrite || statusMutation.isPending}
              onClick={() => void handleStatus('ready')}
            >
              {statusMutation.isPending ? (
                <Loader2 className="h-3.5 w-3.5 me-1.5 animate-spin" />
              ) : (
                <Play className="h-3.5 w-3.5 me-1.5" />
              )}
              {t('Start')}
            </Button>
          ) : (
            <Button
              variant="outline"
              size="sm"
              className="h-8 text-[13px]"
              disabled={!canWrite || !ready}
              onClick={() => setStopOpen(true)}
            >
              <Square className="h-3.5 w-3.5 me-1.5" />
              {t('Stop')}
            </Button>
          )}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <RowActionsMenuTrigger />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem
                onClick={() => {
                  void navigator.clipboard.writeText(sandbox.$id)
                  toast.success(t('Copied to clipboard'))
                }}
              >
                <MenuItemContent icon={Copy}>{t('Copy ID')}</MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuItem
                disabled={!canWrite || !forkable}
                onClick={() => setForkOpen(true)}
              >
                <MenuItemContent icon={GitFork}>{t('Fork')}</MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                disabled={!canWrite || sandbox.status === 'deleting'}
                onClick={() => setDeleteOpen(true)}
              >
                <MenuItemContent icon={Trash2}>{t('Delete')}</MenuItemContent>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </header>

      <div className="flex flex-col lg:min-h-0 lg:flex-1 lg:flex-row">
        <section
          aria-label={t('Terminal')}
          className="flex h-[60dvh] min-w-0 flex-col bg-background lg:h-auto lg:flex-1 lg:border-e lg:border-border"
        >
          {!ready ? (
            <SandboxState
              sandbox={sandbox}
              canWrite={canWrite}
              isStarting={statusMutation.isPending}
              onStart={() => void handleStatus('ready')}
              onDelete={() => setDeleteOpen(true)}
            />
          ) : canWrite ? (
            <Terminals projectId={projectId} sandboxId={sandbox.$id} />
          ) : (
            <p className="m-auto px-6 text-center text-[13px] text-muted-foreground">
              {t("You don't have permission to run commands in sandboxes.")}
            </p>
          )}
        </section>

        <aside className="flex w-full shrink-0 flex-col border-t border-border lg:min-h-0 lg:w-[400px] lg:border-t-0">
          <Tabs
            value={ready ? panel : 'details'}
            onValueChange={setPanel}
            className="flex min-h-0 flex-1 flex-col gap-0"
          >
            <div className="shrink-0 border-b border-border px-4 py-2">
              <TabsList className="h-8">
                <TabsTrigger
                  value="previews"
                  className="text-[13px]"
                  disabled={!ready}
                >
                  {t('Previews')}
                </TabsTrigger>
                <TabsTrigger
                  value="files"
                  className="text-[13px]"
                  disabled={!ready}
                >
                  {t('Files')}
                </TabsTrigger>
                <TabsTrigger value="details" className="text-[13px]">
                  {t('Details')}
                </TabsTrigger>
              </TabsList>
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto p-4">
              {/* Read only from a running sandbox: listing a stopped one would start it. */}
              {ready && (
                <>
                  <TabsContent value="previews" className="mt-0">
                    <Ports
                      projectId={projectId}
                      sandboxId={sandbox.$id}
                      canWrite={canWrite}
                    />
                  </TabsContent>
                  <TabsContent value="files" className="mt-0">
                    <Files
                      projectId={projectId}
                      sandboxId={sandbox.$id}
                      canWrite={canWrite}
                    />
                  </TabsContent>
                </>
              )}
              <TabsContent value="details" className="mt-0">
                <Details sandbox={sandbox} />
              </TabsContent>
            </div>
          </Tabs>
        </aside>
      </div>

      {ready && <PortAnnouncer projectId={projectId} sandboxId={sandbox.$id} />}

      <ConfirmActionDialog
        open={deleteOpen}
        onOpenChange={setDeleteOpen}
        title={t('Delete sandbox')}
        description={t(
          'The sandbox, its files and its processes are deleted. This cannot be undone.',
        )}
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={handleDelete}
        isConfirming={deleteMutation.isPending}
      />

      <ForkSandbox
        sandbox={sandbox}
        open={forkOpen}
        onOpenChange={setForkOpen}
        onFork={(forkId) => void handleFork(forkId)}
        isLoading={forkMutation.isPending}
      />

      <ConfirmActionDialog
        open={stopOpen}
        onOpenChange={setStopOpen}
        title={t('Stop sandbox')}
        description={t(
          'Its files are saved and its compute is freed. Running processes and open terminals end. Start it again to pick up where you left off.',
        )}
        confirmLabel={t('Stop')}
        onConfirm={() => void handleStatus('stopped')}
        isConfirming={statusMutation.isPending}
      />
    </div>
  )
}

/**
 * Tells the user when a server starts listening, with its preview a click
 * away. Ports seen when the page opens are not announced.
 */
function PortAnnouncer({
  projectId,
  sandboxId,
}: {
  projectId: string
  sandboxId: string
}) {
  const t = useT()
  const { ports, isLoading } = useSandboxPorts(projectId, sandboxId)
  const seen = useRef<Set<number> | null>(null)

  useEffect(() => {
    if (isLoading) return
    if (seen.current === null) {
      seen.current = new Set(ports.map(({ port }) => port))
      return
    }
    for (const { port, url } of ports) {
      if (seen.current.has(port)) continue
      seen.current.add(port)
      if (!url) continue
      toast.success(t('New preview available'), {
        description: `${t('Port')}: ${port}`,
        action: {
          label: t('Open preview'),
          onClick: () => window.open(url, '_blank', 'noopener,noreferrer'),
        },
      })
    }
  }, [ports, isLoading, t])

  return null
}

function Details({ sandbox }: { sandbox: Sandbox }) {
  const t = useT()
  return (
    <dl className="grid grid-cols-[minmax(0,140px)_minmax(0,1fr)] gap-x-4 gap-y-3 text-[13px]">
      <dt className="text-muted-foreground">{t('Status')}</dt>
      <dd>
        <SandboxStatusBadge status={sandbox.status} />
      </dd>
      <dt className="text-muted-foreground">{t('Image')}</dt>
      <dd>{imageName(sandbox.image)}</dd>
      <dt className="text-muted-foreground">{t('Size')}</dt>
      <dd>{specificationName(sandbox.specification)}</dd>
      {sandbox.idleTimeout > 0 && (
        <>
          <dt className="text-muted-foreground">{t('Stops when idle for')}</dt>
          <dd>
            {new Intl.NumberFormat(getActiveLanguage(), {
              style: 'unit',
              unit: 'minute',
              unitDisplay: 'long',
            }).format(Math.round(sandbox.idleTimeout / 60))}
          </dd>
        </>
      )}
      {sandbox.storage > 0 && (
        <>
          <dt className="text-muted-foreground">{t('Saved files')}</dt>
          <dd className="font-mono text-[12px]">
            {formatDecimalBytes(sandbox.storage)}
          </dd>
        </>
      )}
      <dt className="text-muted-foreground">{t('Created')}</dt>
      <dd>
        <DateTooltip
          date={sandbox.$createdAt}
          className="font-mono text-[12px] text-muted-foreground"
        />
      </dd>
      {sandbox.stoppedAt && (
        <>
          <dt className="text-muted-foreground">{t('Stopped')}</dt>
          <dd>
            <DateTooltip
              date={sandbox.stoppedAt}
              className="font-mono text-[12px] text-muted-foreground"
            />
          </dd>
        </>
      )}
    </dl>
  )
}
