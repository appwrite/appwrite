import { useMemo, useState, type ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import { useParams } from '@tanstack/react-router'
import { AlertCircle, ShieldCheck } from 'lucide-react'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import {
  RESOURCE_CARD_GRID_CLASSNAME,
  RESOURCE_CARD_INTERACTIVE_CLASSNAME,
  RESOURCE_CARD_PADDED_CLASSNAME,
  RESOURCE_CARD_SHELL_CLASSNAME,
} from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { ServiceHeader } from '@/components/pages/projects/$projectId/shared/ServiceHeader'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  canManageVideoProviders,
  canSeeVideoProviders,
} from '@/lib/console-access-checks'
import { isCloudProfile } from '@/lib/console-profiles'
import { useT } from '@/lib/i18n/translate'
import {
  useDeleteVideoProvider,
  useOrganizationScopes,
  useProject,
  useVideoProviders,
} from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  getLicensingProviderTypes,
  readVideoProviderOptions,
  VIDEO_PROVIDER_LABELS,
  type VideoProviderType,
} from '@/lib/videos/drm'
import { describeVideoDrmError } from '@/lib/videos/drm-errors'
import { getVideosServiceTabs } from '../_components/videos-service-tabs'
import { ProviderDrawer } from './_components/ProviderDrawer'

/** The outputs each provider type licenses, as its card names them. */
const LICENSES: Record<VideoProviderType, string> = {
  widevine: 'DASH, CMAF',
  playready: 'DASH, CMAF',
  fairplay: 'CMAF (HLS)',
  clearkey: 'DASH, CMAF',
}

const PRODUCTION_TYPES: VideoProviderType[] = [
  'widevine',
  'playready',
  'fairplay',
]

export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false }) as { projectId: string }
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canManageVideoProviders(access, features)
  const writeDisabledReason = canWrite
    ? undefined
    : t("You don't have permission to manage DRM providers.")
  const { data, isLoading, isFetching, error, refetch } =
    useVideoProviders(projectId)
  const deleteMutation = useDeleteVideoProvider(projectId)

  const [drawerType, setDrawerType] = useState<VideoProviderType | null>(null)
  const [drawerOpen, setDrawerOpen] = useState(false)
  const [deleting, setDeleting] = useState<Models.VideoProvider | null>(null)
  // The API refuses Clear Key outside development mode; there is no flag to ask first.
  const [clearKeyUnavailable, setClearKeyUnavailable] = useState(false)

  const providers = useMemo(() => data?.providers ?? [], [data?.providers])
  const byType = (type: VideoProviderType) =>
    providers.find((provider) => provider.provider === type) ?? null
  const showClearKey = !isCloudProfile() || Boolean(byType('clearkey'))

  const tabs = useMemo(
    () =>
      getVideosServiceTabs(projectId, {
        showProviders: canSeeVideoProviders(access, features),
      }).map((tab) => ({ ...tab, label: t(tab.label) })),
    [projectId, t, access, features],
  )

  const openDrawer = (type: VideoProviderType) => {
    setDrawerType(type)
    setDrawerOpen(true)
  }

  const confirmDelete = () => {
    if (!deleting) return
    deleteMutation.mutate(deleting.$id, {
      onSuccess: () => {
        toast.success(t('Provider deleted'))
        setDeleting(null)
        setDrawerOpen(false)
      },
      onError: (err) => {
        const described = describeVideoDrmError(err)
        toast.error(
          described
            ? t(described.message)
            : getErrorMessage(err) || t('Failed to delete the provider'),
        )
      },
    })
  }

  const remainingAfterDelete = deleting
    ? providers.filter((provider) => provider.$id !== deleting.$id)
    : providers
  const leavesOutputUnlicensed =
    deleting?.enabled &&
    (getLicensingProviderTypes('cmaf', remainingAfterDelete)?.length === 0 ||
      getLicensingProviderTypes('dash', remainingAfterDelete)?.length === 0)

  const renderCard = (type: VideoProviderType) => {
    const provider = byType(type)
    const options = provider ? readVideoProviderOptions(provider) : null
    const detail =
      type === 'widevine'
        ? options?.signer
        : options?.endpoint
          ? hostOf(options.endpoint)
          : undefined
    const unavailable = type === 'clearkey' && clearKeyUnavailable && !provider
    return (
      <button
        key={type}
        type="button"
        onClick={() => openDrawer(type)}
        disabled={unavailable}
        data-provider={type}
        className={cn(
          'flex w-full min-w-0 flex-col gap-2 text-start',
          RESOURCE_CARD_PADDED_CLASSNAME,
          RESOURCE_CARD_INTERACTIVE_CLASSNAME,
          RESOURCE_CARD_SHELL_CLASSNAME,
          unavailable && 'cursor-not-allowed opacity-60',
        )}
      >
        <div className="flex w-full min-w-0 items-center justify-between gap-2">
          <span className="truncate text-[13px] font-medium text-foreground">
            {provider?.name || VIDEO_PROVIDER_LABELS[type]}
          </span>
          <ProviderStatus provider={provider} />
        </div>
        <div className="flex min-w-0 items-center gap-2 text-[12px] text-muted-foreground">
          <span className="shrink-0">
            {VIDEO_PROVIDER_LABELS[type]} · {LICENSES[type]}
          </span>
          {detail ? (
            <span className="truncate font-mono text-[11px]">{detail}</span>
          ) : null}
        </div>
        {unavailable ? (
          <span className="text-[12px] text-muted-foreground">
            {t('Clear Key works only when Appwrite runs in development mode.')}
          </span>
        ) : null}
      </button>
    )
  }

  let body: ReactNode
  if (error && providers.length === 0) {
    body = (
      <div className="flex items-center justify-center rounded-lg border border-border bg-card px-6 py-12">
        <div className="max-w-lg text-center">
          <AlertCircle className="mx-auto h-5 w-5 text-muted-foreground" />
          <p className="mt-3 text-[14px] font-medium text-foreground">
            {t('Failed to load DRM providers')}
          </p>
          <p className="mx-auto mt-1 max-w-md text-[13px] text-muted-foreground">
            {getErrorMessage(error)}
          </p>
          <Button
            variant="outline"
            size="sm"
            className="mt-4 h-8 text-[13px]"
            onClick={() => void refetch()}
            disabled={isFetching}
          >
            {t('Try again')}
          </Button>
        </div>
      </div>
    )
  } else if (isLoading && providers.length === 0) {
    body = (
      <div className="rounded-lg border border-border bg-card py-12 text-center">
        <p className="text-[13px] text-muted-foreground">
          {t('Loading DRM providers...')}
        </p>
      </div>
    )
  } else {
    body = (
      <>
        <div className={RESOURCE_CARD_GRID_CLASSNAME}>
          {PRODUCTION_TYPES.map(renderCard)}
        </div>
        {showClearKey ? (
          <>
            <div className="my-6 flex w-full items-center gap-3 text-[12px] text-muted-foreground">
              <div className="h-px flex-1 bg-border" />
              <span className="font-medium text-foreground/80">
                {t('Development')}
              </span>
              <div className="h-px flex-1 bg-border" />
            </div>
            <div className={RESOURCE_CARD_GRID_CLASSNAME}>
              {renderCard('clearkey')}
            </div>
          </>
        ) : null}
      </>
    )
  }

  return (
    <div className="flex flex-col">
      <ServiceHeader
        title={t('Videos')}
        tabs={tabs}
        activeTab="providers"
        showRefresh
        onRefresh={() => void refetch()}
        isRefreshing={isFetching}
        hideToolbar
        fullWidthBorder
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
        <div className="mb-6 flex items-start gap-3 pt-5">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
          <p className="text-[13px] text-muted-foreground">
            {t(
              'Connect your DRM accounts to protect videos. Appwrite encrypts a protected video once, with a key it keeps, and asks the provider of each DRM system for a license after it checks that the viewer may watch.',
            )}{' '}
            <DocsRouteLink
              href="/docs/products/videos/drm"
              className="text-foreground underline underline-offset-2"
            >
              {t('Learn more')}
            </DocsRouteLink>
          </p>
        </div>
        {body}
      </div>

      <ProviderDrawer
        open={drawerOpen}
        onOpenChange={setDrawerOpen}
        projectId={projectId}
        type={drawerType}
        provider={drawerType ? byType(drawerType) : null}
        canWrite={canWrite}
        writeDisabledReason={writeDisabledReason}
        onDelete={setDeleting}
        onClearKeyUnavailable={() => setClearKeyUnavailable(true)}
      />
      <ConfirmActionDialog
        open={!!deleting}
        onOpenChange={(open) => {
          if (!open) setDeleting(null)
        }}
        title={t('Delete provider')}
        description={
          <>
            {t('Delete')} &quot;{deleting?.name ?? ''}&quot;?{' '}
            {leavesOutputUnlicensed
              ? t(
                  'Protected videos it licenses stop playing until another provider licenses them.',
                )
              : t('Its credentials are deleted. This action cannot be undone.')}
          </>
        }
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={confirmDelete}
        isConfirming={deleteMutation.isPending}
      />
    </div>
  )
}

function ProviderStatus({
  provider,
}: {
  provider: Models.VideoProvider | null
}) {
  const t = useT()
  if (!provider) {
    return (
      <Badge variant="info" className="shrink-0 text-[11px]">
        {t('Not connected')}
      </Badge>
    )
  }
  return provider.enabled ? (
    <Badge variant="success" className="shrink-0 text-[11px]">
      {t('enabled')}
    </Badge>
  ) : (
    <Badge variant="inactive" className="shrink-0 text-[11px]">
      {t('disabled')}
    </Badge>
  )
}

function hostOf(url: string): string {
  try {
    return new URL(url.split('{').join('').split('}').join('')).host
  } catch {
    return url
  }
}
