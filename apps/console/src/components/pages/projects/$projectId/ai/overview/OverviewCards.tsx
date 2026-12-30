import type { ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import { Check } from 'lucide-react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { AIProviderIcon } from '@/components/global/shared/AIProviderIcon'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Badge } from '@/components/ui/badge'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { getGenerationsLinkProps, modelFilter } from '@/lib/ai/generation-links'
import { AI_REGIONS, splitModel } from '@/lib/ai/providers'
import { useT } from '@/lib/i18n/translate'
import { formatAICount, type AIModelSpend } from '@/lib/usage/ai-usage'
import { formatUsd } from '@/lib/usage/format-metric'
import { parseFeatureNotificationIds } from '@/lib/user-prefs-keys'
import { cn } from '@/lib/utils'
import { AI_ROUTER_INTEREST_FEATURE_ID } from '../_components/ComingSoon'
import {
  GuardrailActionBadge,
  GuardrailType,
} from '../_components/GuardrailCells'
import { getProviderTypeName } from '../_components/use-ai-access'
import { ProviderStatusBadge } from '../providers/_components/ProviderStatusBadge'
import { OverviewCard } from '../../shared/OverviewCard'
import { OverviewCardBody } from './OverviewCardBody'

/** How many rows a list card shows. */
const CARD_ROWS_LIMIT = 4

const ROW_CLASS =
  'flex min-h-[52px] items-center gap-3 border-b border-border px-6 py-2.5 last:border-b-0'
const LINK_ROW_CLASS = cn(ROW_CLASS, 'transition-colors hover:bg-muted/30')

type ListState = {
  isLoading: boolean
  error: unknown
  onRetry: () => void
}

function RowIcon({ children }: { children: ReactNode }) {
  return (
    <span
      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40"
      aria-hidden
    >
      {children}
    </span>
  )
}

function countLabel(
  count: number,
  one: string,
  many: string,
  none: string,
): string {
  if (count === 0) return none
  if (count === 1) return one
  return many.replace('{count}', count.toLocaleString(getIntlLocale()))
}

/** The project's providers, `appwrite` first, with whether each can be called. */
export function ProvidersCard({
  projectId,
  providers,
  policy,
  ...state
}: {
  projectId: string
  providers: Models.AiProvider[]
  /** Checked against each provider's terms. Without it, no provider reads as blocked. */
  policy?: Pick<Models.PolicyAiData, 'retention' | 'regions' | 'training'>
} & ListState) {
  const t = useT()
  const visible = providers.slice(0, CARD_ROWS_LIMIT)
  const enabled = providers.filter((provider) => provider.enabled).length

  return (
    <OverviewCard
      title={t('Providers')}
      subtitle={
        providers.length > 0
          ? t('{enabled} of {total} enabled')
              .replace('{enabled}', enabled.toLocaleString(getIntlLocale()))
              .replace('{total}', providers.length.toLocaleString(getIntlLocale()))
          : t('Models you can generate with')
      }
      action={{
        to: '/projects/$projectId/ai/providers',
        params: { projectId },
        label: t('View providers'),
      }}
    >
      {visible.length > 0 ? (
        <div>
          {visible.map((provider) => (
            <Link
              key={provider.$id}
              to="/projects/$projectId/ai/providers/$providerId"
              params={{ projectId, providerId: provider.$id }}
              className={LINK_ROW_CLASS}
            >
              <RowIcon>
                <AIProviderIcon type={provider.provider} size="sm" />
              </RowIcon>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[13px] font-medium text-foreground">
                  {provider.name}
                </span>
                <span className="block truncate text-[12px] text-muted-foreground">
                  {getProviderTypeName(provider.provider, t)}
                </span>
              </span>
              <ProviderStatusBadge provider={provider} policy={policy} />
            </Link>
          ))}
        </div>
      ) : (
        <OverviewCardBody
          {...state}
          errorTitle={t('Failed to load providers')}
          emptyTitle={t('No providers yet')}
        />
      )}
    </OverviewCard>
  )
}

/** The project's guardrails, with what each does when it finds something. */
export function GuardrailsCard({
  projectId,
  guardrails,
  ...state
}: {
  projectId: string
  guardrails: Models.AiGuardrail[]
} & ListState) {
  const t = useT()
  const visible = guardrails.slice(0, CARD_ROWS_LIMIT)

  return (
    <OverviewCard
      title={t('Guardrails')}
      subtitle={countLabel(
        guardrails.length,
        t('1 guardrail'),
        t('{count} guardrails'),
        t('No guardrails yet'),
      )}
      action={{
        to: '/projects/$projectId/ai/guardrails',
        params: { projectId },
        label: t('View guardrails'),
      }}
    >
      {visible.length > 0 ? (
        <div>
          {visible.map((guardrail) => (
            <Link
              key={guardrail.$id}
              to="/projects/$projectId/ai/guardrails"
              params={{ projectId }}
              search={{ guardrailId: guardrail.$id }}
              className={LINK_ROW_CLASS}
            >
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[13px] font-medium text-foreground">
                  {guardrail.name}
                </span>
                <span className="block truncate text-[12px] text-muted-foreground">
                  <GuardrailType type={guardrail.type} />
                </span>
              </span>
              <GuardrailActionBadge action={guardrail.action} />
            </Link>
          ))}
        </div>
      ) : (
        <OverviewCardBody
          {...state}
          errorTitle={t('Failed to load guardrails')}
          emptyTitle={t('No guardrails yet')}
          emptyDescription={t(
            'Flag, redact or block secrets, personal data and words in text generations.',
          )}
        />
      )}
    </OverviewCard>
  )
}

function SettingRow({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className={cn(ROW_CLASS, 'justify-between')}>
      <span className="shrink-0 text-[13px] text-muted-foreground">
        {label}
      </span>
      <span className="min-w-0 truncate text-end text-[13px] font-medium text-foreground">
        {value}
      </span>
    </div>
  )
}

/** What the project's data policy lets generations use. */
export function DataPolicyCard({
  projectId,
  policy,
  ...state
}: {
  projectId: string
  policy?: Pick<Models.PolicyAiData, 'retention' | 'regions' | 'training'>
} & ListState) {
  const t = useT()
  const allowed = (value: boolean) => (value ? t('Allowed') : t('Not allowed'))
  // No regions, or every one, lets any model run.
  const anyRegion =
    !policy ||
    policy.regions.length === 0 ||
    policy.regions.length >= AI_REGIONS.length
  const regions = anyRegion
    ? t('Any region')
    : AI_REGIONS.filter((region) => policy.regions.includes(region.id))
        .map((region) => t(region.label))
        .join(', ')

  return (
    <OverviewCard
      title={t('Data policy')}
      subtitle={t('Which models generations may use')}
      action={{
        to: '/projects/$projectId/ai/data-policy',
        params: { projectId },
        label: t('View data policy'),
      }}
    >
      {policy ? (
        <div>
          <SettingRow
            label={t('Data retention')}
            value={allowed(policy.retention)}
          />
          <SettingRow
            label={t('Model training')}
            value={allowed(policy.training)}
          />
          <SettingRow
            label={t('Regions')}
            value={<span title={regions}>{regions}</span>}
          />
        </div>
      ) : (
        <OverviewCardBody
          {...state}
          errorTitle={t('Failed to load the data policy')}
          emptyTitle={t('Failed to load the data policy')}
        />
      )}
    </OverviewCard>
  )
}

/** The router is not built yet: what it will do, and whether you asked to hear. */
export function RouterCard({ projectId }: { projectId: string }) {
  const t = useT()
  const { account } = useAuth()
  const interested = parseFeatureNotificationIds(
    (account as Models.User<Models.Preferences> | null | undefined)?.prefs,
  ).includes(AI_ROUTER_INTEREST_FEATURE_ID)

  return (
    <OverviewCard
      title={t('Router')}
      subtitle={t('One model name for many models')}
      headerAction={
        <Badge variant="info" className="text-[10px]">
          {t('Coming soon')}
        </Badge>
      }
      action={{
        to: '/projects/$projectId/ai/router',
        params: { projectId },
        label: t('View router'),
      }}
    >
      <div className="flex flex-1 flex-col justify-center gap-3 px-6 py-5">
        <p className="text-[13px] text-muted-foreground">
          {t(
            'One model name that picks the real model for each request, by price, latency or your own order, and falls back to the next one when a provider fails.',
          )}
        </p>
        {interested ? (
          <p className="flex items-center gap-1.5 text-[12px] text-foreground">
            <Check className="h-3.5 w-3.5 shrink-0 text-emerald-600 dark:text-emerald-400" />
            {t("You'll be notified when the router is available.")}
          </p>
        ) : null}
      </div>
    </OverviewCard>
  )
}

/** The values an app needs to call the AI service, and the Connect dialog. */
export function ConnectCard({
  projectId,
  endpoint,
  onConnect,
}: {
  projectId: string
  endpoint: string
  /** Opens the Connect dialog on its AI tab. Unset where it can't open. */
  onConnect?: () => void
}) {
  const t = useT()
  return (
    <OverviewCard
      title={t('Connect')}
      subtitle={t('Generate from your app with an SDK')}
      action={{
        label: t('Connect'),
        onClick: () => onConnect?.(),
        disabled: !onConnect,
      }}
    >
      <div>
        <div className={cn(ROW_CLASS, 'justify-between')}>
          <span className="shrink-0 text-[13px] text-muted-foreground">
            {t('API endpoint')}
          </span>
          <CopyableId
            id={endpoint}
            size="sm"
            dir="ltr"
            constrainToContainer
            copyToastLabel={t('Endpoint')}
          />
        </div>
        <div className={cn(ROW_CLASS, 'justify-between')}>
          <span className="shrink-0 text-[13px] text-muted-foreground">
            {t('Project ID')}
          </span>
          <CopyableId
            id={projectId}
            size="sm"
            dir="ltr"
            constrainToContainer
            copyToastLabel={t('Project ID')}
          />
        </div>
      </div>
    </OverviewCard>
  )
}

/**
 * The models that cost most in the last 24 hours. A model opens its
 * generations when the member can read them.
 */
export function TopModelsCard({
  projectId,
  rows,
  providers,
  canSeeGenerations,
  ...state
}: {
  projectId: string
  rows: AIModelSpend[]
  /** Resolves each model's provider logo. */
  providers: Models.AiProvider[]
  canSeeGenerations: boolean
} & ListState) {
  const t = useT()
  const visible = rows.slice(0, CARD_ROWS_LIMIT)
  const providerType = (model: string) =>
    providers.find((provider) => provider.$id === splitModel(model).providerId)
      ?.provider

  return (
    <OverviewCard
      title={t('Top models')}
      subtitle={t('By spend in the last 24 hours')}
      action={{
        to: '/projects/$projectId/usage/$categoryId',
        params: { projectId, categoryId: 'ai' },
        label: t('View usage'),
      }}
    >
      {visible.length > 0 && !state.error ? (
        <div>
          {visible.map((row) => {
            // A request refused before it reached a model has none.
            const model = row.label === 'Unknown' ? null : row.label
            const content = (
              <>
                <RowIcon>
                  <AIProviderIcon
                    type={model ? providerType(model) : null}
                    size="sm"
                  />
                </RowIcon>
                {model ? (
                  <span
                    className="min-w-0 flex-1 truncate font-mono text-[12px] text-foreground"
                    title={model}
                    dir="ltr"
                  >
                    {model}
                  </span>
                ) : (
                  <span className="min-w-0 flex-1 truncate text-[13px] text-muted-foreground">
                    {t('No model')}
                  </span>
                )}
                <span className="shrink-0 text-end tabular-nums">
                  <span className="block text-[13px] text-foreground">
                    {row.cost === null ? '-' : formatUsd(row.cost)}
                  </span>
                  <span className="block text-[12px] text-muted-foreground">
                    {t('{count} requests').replace(
                      '{count}',
                      formatAICount(row.requests),
                    )}
                  </span>
                </span>
              </>
            )
            return canSeeGenerations && model ? (
              <Link
                key={row.id}
                {...getGenerationsLinkProps(projectId, [modelFilter(model)])}
                className={LINK_ROW_CLASS}
              >
                {content}
              </Link>
            ) : (
              <div key={row.id} className={ROW_CLASS}>
                {content}
              </div>
            )
          })}
        </div>
      ) : (
        <OverviewCardBody
          {...state}
          errorTitle={t("Couldn't load models")}
          emptyTitle={t('No requests yet')}
        />
      )}
    </OverviewCard>
  )
}
