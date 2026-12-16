import { Trash2 } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { GatewayProviderIcon } from '@/components/global/shared/GatewayProviderIcon'
import { Button } from '@/components/ui/button'
import type { GatewayProvider } from '@/lib/appwrite/gateway'
import { formatDateTime } from '@/lib/date-utils'
import { useT } from '@/lib/i18n/translate'
import { DisabledTooltip } from '../../../../_components/DisabledTooltip'
import { getProviderTypeName } from '../../../../_components/use-gateway-access'
import { SettingsCard } from './SettingsCard'

const FIELD_LABEL_CLASS =
  'mb-1.5 text-[11px] font-medium uppercase tracking-wide text-muted-foreground'

/** What can't be changed about a provider: its ID, type and timestamps. */
export function ProviderDetailsCard({
  provider,
}: {
  provider: GatewayProvider
}) {
  const t = useT()

  return (
    <SettingsCard
      title={t('Details')}
      description={t('Provider ID, type, and timestamps.')}
    >
      <div className="space-y-4">
        <div className="grid gap-4 sm:grid-cols-2">
          <div className="min-w-0">
            <p className={FIELD_LABEL_CLASS}>{t('Provider ID')}</p>
            <CopyableId id={provider.$id} size="sm" />
          </div>
          <div>
            <p className={FIELD_LABEL_CLASS}>{t('Type')}</p>
            <p className="flex items-center gap-2 text-[13px] text-foreground">
              <GatewayProviderIcon type={provider.provider} size="sm" />
              {getProviderTypeName(provider.provider, t)}
            </p>
          </div>
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <p className={FIELD_LABEL_CLASS}>{t('Created')}</p>
            <DateTooltip
              date={provider.$createdAt}
              className="text-[13px] text-foreground"
              showFormattedDate
            />
          </div>
          <div>
            <p className={FIELD_LABEL_CLASS}>{t('Updated')}</p>
            <DateTooltip
              date={provider.$updatedAt || provider.$createdAt}
              className="text-[13px] text-foreground"
              showFormattedDate
            />
          </div>
        </div>
      </div>
    </SettingsCard>
  )
}

interface ProviderDeleteCardProps {
  provider: GatewayProvider
  /** Whether the member may delete providers. */
  canWrite: boolean
  isDeleting: boolean
  /** Opens the confirmation. */
  onDelete: () => void
}

/** The delete card of a provider. The page confirms before it deletes. */
export function ProviderDeleteCard({
  provider,
  canWrite,
  isDeleting,
  onDelete,
}: ProviderDeleteCardProps) {
  const t = useT()
  const [before, after = ''] = t(
    'The provider and its API key will be permanently deleted. Generations that use {models} models will start to fail.',
  ).split('{models}')

  return (
    <div className="rounded-xl border border-destructive/50 bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Delete provider')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {before}
          <code dir="ltr" className="font-mono text-[12px] text-foreground">
            {provider.$id}/…
          </code>
          {after}
        </p>
      </div>
      <div className="border-t border-destructive/20" />
      <div className="px-6 py-4">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-muted">
            <GatewayProviderIcon type={provider.provider} size="md" />
          </div>
          <div className="flex-1 min-w-0">
            <p className="text-[14px] font-medium text-foreground truncate">
              {provider.name}
            </p>
            {provider.$updatedAt ? (
              <p className="text-[12px] text-muted-foreground">
                {t('Last updated:')} {formatDateTime(provider.$updatedAt)}
              </p>
            ) : null}
          </div>
        </div>
      </div>
      <div className="px-6 py-4 border-t border-destructive/20 bg-destructive/5">
        <DisabledTooltip
          tooltip={
            canWrite
              ? undefined
              : t("You don't have permission to delete providers.")
          }
        >
          <Button
            type="button"
            variant="destructive"
            size="sm"
            className="h-9 text-[13px]"
            onClick={onDelete}
            disabled={!canWrite || isDeleting}
          >
            <Trash2 className="me-1.5 h-4 w-4" />
            {t('Delete')}
          </Button>
        </DisabledTooltip>
      </div>
    </div>
  )
}
