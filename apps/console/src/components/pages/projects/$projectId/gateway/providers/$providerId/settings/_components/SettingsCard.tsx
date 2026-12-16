import type { ReactNode } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import type {
  GatewayProvider,
  GatewayProviderCreateType,
} from '@/lib/appwrite/gateway'
import { useT } from '@/lib/i18n/translate'
import {
  useUpdateGatewayProvider,
  type UpdateGatewayProviderData,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DisabledTooltip } from '../../../../_components/DisabledTooltip'

/** What every settings card of a provider is given. */
export interface ProviderSettingsCardProps {
  projectId: string
  provider: GatewayProvider
  /** The type the provider is updated through. */
  type: GatewayProviderCreateType
  /** Whether the member may update providers. */
  canWrite: boolean
}

interface SettingsCardProps {
  title: string
  description?: ReactNode
  children: ReactNode
  /** The update button, and anything said next to it. */
  footer?: ReactNode
}

/** One setting of a provider, with its own update button. */
export function SettingsCard({
  title,
  description,
  children,
  footer,
}: SettingsCardProps) {
  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">{title}</h3>
        {description ? (
          <p className="text-[13px] text-muted-foreground mt-2">
            {description}
          </p>
        ) : null}
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">{children}</div>
      {footer ? (
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-wrap items-center gap-3">
          {footer}
        </div>
      ) : null}
    </div>
  )
}

interface UpdateButtonProps {
  /** Nothing to save yet, or a save is running. */
  disabled: boolean
  canWrite: boolean
  onClick: () => void
}

/** The card's "Update" button. Without permission it says why it is off. */
export function UpdateButton({
  disabled,
  canWrite,
  onClick,
}: UpdateButtonProps) {
  const t = useT()
  return (
    <DisabledTooltip
      tooltip={
        canWrite
          ? undefined
          : t("You don't have permission to update providers.")
      }
    >
      <Button
        type="button"
        size="sm"
        className="h-9 text-[13px]"
        disabled={disabled || !canWrite}
        onClick={onClick}
      >
        {t('Update')}
      </Button>
    </DisabledTooltip>
  )
}

type ProviderChanges = Omit<UpdateGatewayProviderData, 'type' | 'providerId'>

/**
 * Updates a provider with only the params a card changed, and says how it
 * went. The API checks a new key or endpoint with the provider first, so a
 * refusal comes back as the error.
 */
export function useProviderSettingsUpdate({
  projectId,
  provider,
  type,
}: Pick<ProviderSettingsCardProps, 'projectId' | 'provider' | 'type'>) {
  const t = useT()
  const mutation = useUpdateGatewayProvider(projectId)

  const update = (
    changes: ProviderChanges,
    successMessage: string,
    onSuccess?: () => void,
  ) => {
    mutation.mutate(
      { type, providerId: provider.$id, ...changes },
      {
        onSuccess: () => {
          toast.success(successMessage)
          onSuccess?.()
        },
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Failed to update provider'))),
      },
    )
  }

  return { update, isPending: mutation.isPending }
}
