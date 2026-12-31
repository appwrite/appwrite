import { useMemo, useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { DisabledTooltip } from '@/components/pages/projects/$projectId/ai/_components/DisabledTooltip'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { useSaveVideoProvider } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { VIDEO_PROVIDER_LABELS, type VideoProviderType } from '@/lib/videos/drm'
import { describeVideoDrmError } from '@/lib/videos/drm-errors'
import {
  getVideoProviderFieldErrors,
  getVideoProviderForm,
  hasVideoProviderChanges,
  isVideoProviderEndpointChanged,
  toVideoProviderParams,
  type VideoProviderForm,
} from '@/lib/videos/drm-providers'
import { ProviderFields } from './ProviderFields'

/** What each provider licenses, shown under the drawer title and on its card. */
export const VIDEO_PROVIDER_DESCRIPTIONS: Record<VideoProviderType, string> = {
  widevine:
    'Licenses protected DASH and CMAF videos in Chrome, Firefox and Edge, and on Android.',
  playready:
    'Licenses protected DASH and CMAF videos in Edge on Windows, and on Xbox and smart TVs.',
  fairplay:
    'Licenses protected CMAF videos in Safari and on Apple devices, through your own key server.',
  clearkey:
    'Licenses protected videos in any browser without protecting the key. For development only.',
}

type Props = {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  type: VideoProviderType | null
  /** The connected provider of `type`, or null to connect one. */
  provider: Models.VideoProvider | null
  canWrite: boolean
  writeDisabledReason?: string
  onDelete: (provider: Models.VideoProvider) => void
  /** Called when the API says Clear Key is not available on this instance. */
  onClearKeyUnavailable: () => void
}

export function ProviderDrawer({
  open,
  onOpenChange,
  projectId,
  type,
  provider,
  canWrite,
  writeDisabledReason,
  onDelete,
  onClearKeyUnavailable,
}: Props) {
  const t = useT()
  const saveMutation = useSaveVideoProvider(projectId)
  const [form, setForm] = useState<VideoProviderForm | null>(null)
  const [validationTouched, setValidationTouched] = useState(false)
  const [apiError, setApiError] = useState<string | null>(null)

  // The form starts over each time the drawer opens on a provider, and not
  // when a refetch hands the same provider back.
  const session = open && type ? `${type}:${provider?.$id ?? 'new'}` : null
  const [formSession, setFormSession] = useState<string | null>(null)
  if (session !== formSession) {
    setFormSession(session)
    if (session && type) {
      setForm(getVideoProviderForm(type, provider))
      setValidationTouched(false)
      setApiError(null)
    }
  }

  const fieldErrors = useMemo(
    () =>
      type && form ? getVideoProviderFieldErrors(type, form, provider) : {},
    [type, form, provider],
  )

  if (!type || !form) {
    return (
      <BaseDrawer open={open} onOpenChange={onOpenChange}>
        <></>
      </BaseDrawer>
    )
  }

  const label = VIDEO_PROVIDER_LABELS[type]
  const updating = Boolean(provider)
  const changed = provider
    ? hasVideoProviderChanges(type, form, provider)
    : true
  const pending = saveMutation.isPending
  const fieldsDisabled = pending || !canWrite
  const visibleErrors = validationTouched ? fieldErrors : {}
  const turningOff = Boolean(provider?.enabled) && !form.enabled

  const patch = (next: Partial<VideoProviderForm>) => {
    setForm((current) => (current ? { ...current, ...next } : current))
    setApiError(null)
  }

  const submit = () => {
    setValidationTouched(true)
    if (Object.keys(fieldErrors).length > 0) return
    saveMutation.mutate(
      {
        type,
        providerId: provider?.$id,
        params: toVideoProviderParams(type, form, provider),
      },
      {
        onSuccess: () => {
          toast.success(
            provider ? t('Provider updated') : t('Provider connected'),
          )
          onOpenChange(false)
        },
        onError: (error) => {
          const described = describeVideoDrmError(error, {
            clearKey: type === 'clearkey',
          })
          if (described?.type === 'general_not_implemented') {
            onClearKeyUnavailable()
          }
          setApiError(
            described
              ? t(described.message)
              : getErrorMessage(error) || t('Failed to save the provider'),
          )
        },
      },
    )
  }

  return (
    <BaseDrawer
      open={open}
      onOpenChange={onOpenChange}
      title={label}
      description={t(VIDEO_PROVIDER_DESCRIPTIONS[type])}
      maxWidth="sm:max-w-lg"
      disableAutoFocus
    >
      <>
        <div className="border-t border-border shrink-0" />
        <div className="flex flex-1 flex-col min-h-0">
          <div className="flex-1 overflow-y-auto">
            <div className="px-6 py-6 space-y-5">
              <div className="rounded-lg border border-border bg-muted/30 p-4">
                <div className="flex items-center justify-between gap-4">
                  <div className="space-y-0.5">
                    <Label
                      htmlFor="video-provider-enabled"
                      className="text-[13px] font-semibold text-foreground"
                    >
                      {t('Enabled')}
                    </Label>
                    <p className="text-[12px] text-muted-foreground">
                      {turningOff
                        ? t(
                            'Protected videos stop getting licenses from this provider while it is off.',
                          )
                        : t('Licenses protected videos of this project.')}
                    </p>
                  </div>
                  <Switch
                    id="video-provider-enabled"
                    checked={form.enabled}
                    onCheckedChange={(enabled) => patch({ enabled })}
                    disabled={fieldsDisabled}
                  />
                </div>
              </div>

              <div className="space-y-2">
                <Label
                  htmlFor="video-provider-name"
                  className="text-[12px] font-medium"
                >
                  {t('Name')}
                </Label>
                <Input
                  id="video-provider-name"
                  value={form.name}
                  onChange={(event) => patch({ name: event.target.value })}
                  className={cn(
                    'text-[13px]',
                    visibleErrors.name && 'border-destructive',
                  )}
                  aria-invalid={visibleErrors.name ? true : undefined}
                  maxLength={128}
                  autoComplete="off"
                  disabled={fieldsDisabled}
                />
                {visibleErrors.name ? (
                  <p className="text-[12px] text-destructive">
                    {t(visibleErrors.name)}
                  </p>
                ) : null}
              </div>

              <ProviderFields
                type={type}
                form={form}
                onChange={patch}
                errors={visibleErrors}
                updating={updating}
                secretsRequired={isVideoProviderEndpointChanged(form, provider)}
                disabled={fieldsDisabled}
              />

              {apiError ? (
                <Alert variant="destructive">
                  <AlertDescription className="text-[13px]">
                    {apiError}
                  </AlertDescription>
                </Alert>
              ) : null}
            </div>
          </div>

          <div className="flex shrink-0 flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-start">
            <DisabledTooltip
              tooltip={!canWrite ? writeDisabledReason : undefined}
            >
              <Button
                size="sm"
                className="h-9 text-[13px]"
                onClick={submit}
                disabled={pending || !canWrite || !changed}
              >
                {updating ? t('Update') : t('Connect')}
              </Button>
            </DisabledTooltip>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-9 text-[13px]"
              onClick={() => onOpenChange(false)}
              disabled={pending}
            >
              {t('Cancel')}
            </Button>
            {provider ? (
              <DisabledTooltip
                tooltip={!canWrite ? writeDisabledReason : undefined}
                className="inline-flex sm:ms-auto"
              >
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-9 text-[13px] sm:ms-auto"
                  onClick={() => onDelete(provider)}
                  disabled={pending || !canWrite}
                >
                  {t('Delete')}
                </Button>
              </DisabledTooltip>
            ) : null}
          </div>
        </div>
      </>
    </BaseDrawer>
  )
}
