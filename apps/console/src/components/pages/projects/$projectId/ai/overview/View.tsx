import { useEffect, useMemo, useState } from 'react'
import { useParams } from '@tanstack/react-router'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { getApiEndpoint } from '@/lib/appwrite/endpoint'
import { formatAIListTotal } from '@/lib/ai/providers'
import { canSeeUsageNav } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  useAIDataPolicy,
  useAIGenerations,
  useAIGuardrails,
  useAIProviders,
  useOrganizationScopes,
  useProject,
  useProjectAIUsageBreakdown,
  useProjectAIUsageChart,
} from '@/lib/react-query/hooks'
import {
  AI_CACHED_INPUT_TOKENS_EVENT_METRIC,
  AI_INPUT_TOKENS_EVENT_METRIC,
  AI_OUTPUT_TOKENS_EVENT_METRIC,
  AI_REQUESTS_EVENT_METRIC,
  formatAICachedInputShare,
  formatAICount,
  getAICachedInputShare,
} from '@/lib/usage/ai-usage'
import { getStableUsageChartDateRange } from '@/lib/usage/usage-date-range'
import { sumUsageChartPoints } from '@/lib/usage/usage-events-common'
import { AIPlanGate, useProjectSupportsAI } from '../../shared/AIPlanGate'
import {
  OverviewStatTiles,
  type OverviewStatTile,
} from '../../shared/OverviewStatTiles'
import { useProjectConnectDialog } from '../../shared/ProjectConnectDialogContext'
import { AIServiceHeader } from '../_components/AIServiceHeader'
import { GenerationsPreview } from '../_components/GenerationsPreview'
import { UsageCard } from '../_components/UsageCard'
import { useAIAccess } from '../_components/use-ai-access'
import {
  ConnectCard,
  DataPolicyCard,
  GuardrailsCard,
  ProvidersCard,
  RouterCard,
  TopModelsCard,
} from './OverviewCards'
import {
  OVERVIEW_GENERATIONS_LIMIT,
  RecentGenerationsCard,
} from './RecentGenerationsCard'

const isInitial = (query: {
  isPending: boolean
  data?: unknown
  isError: boolean
}) => query.isPending && !query.data && !query.isError

/** The AI service at a glance: usage, the newest generations and each tab's state. */
export function View() {
  const { projectId } = useParams({ strict: false }) as { projectId: string }
  const {
    supportsAI,
    isLoading: planLoading,
    organizationId,
  } = useProjectSupportsAI(projectId)

  let body = null
  if (!planLoading) {
    body = supportsAI ? (
      <Overview projectId={projectId} />
    ) : (
      // The API refuses AI on a plan without it, so nothing is asked for.
      <AIPlanGate organizationId={organizationId}>
        <GenerationsPreview projectId={projectId} />
      </AIPlanGate>
    )
  }

  return (
    <div className="flex flex-col">
      <AIServiceHeader projectId={projectId} activeTab="overview" hideToolbar />
      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
        {body}
      </div>
    </div>
  )
}

/** Rendered only on a plan with AI. Each card shows only to members who can read it. */
function Overview({ projectId }: { projectId: string }) {
  const t = useT()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const {
    canSeeGenerations,
    canSeeProviders,
    canSeeGuardrails,
    canCreateGenerations,
    tabs,
    isLoading: isAccessLoading,
  } = useAIAccess(projectId)
  const canSeeDataPolicy = tabs.includes('data-policy')
  // Until the member's scopes load, every card counts as allowed, and the
  // first render has the profile without its debug override: wait for both,
  // so a member never asks for what they can't read.
  const [profileSynced, setProfileSynced] = useState(false)
  useEffect(() => setProfileSynced(true), [])
  const readable = (allowed: boolean) =>
    allowed && !isAccessLoading && profileSynced ? projectId : null
  const showUsage = features.usageStats && canSeeUsageNav(access, features)
  const projectConnect = useProjectConnectDialog()

  const generations = useAIGenerations(
    readable(canSeeGenerations),
    0,
    OVERVIEW_GENERATIONS_LIMIT,
  )
  const providers = useAIProviders(readable(canSeeProviders))
  const guardrails = useAIGuardrails(readable(canSeeGuardrails))
  const dataPolicy = useAIDataPolicy(readable(canSeeDataPolicy))

  const dateRange = useMemo(() => getStableUsageChartDateRange(), [])
  const requestsQuery = useProjectAIUsageChart(
    projectId,
    AI_REQUESTS_EVENT_METRIC,
    dateRange,
    showUsage,
  )
  const inputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_INPUT_TOKENS_EVENT_METRIC,
    dateRange,
    showUsage,
  )
  const cachedInputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_CACHED_INPUT_TOKENS_EVENT_METRIC,
    dateRange,
    showUsage,
  )
  const outputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_OUTPUT_TOKENS_EVENT_METRIC,
    dateRange,
    showUsage,
  )
  const modelsQuery = useProjectAIUsageBreakdown(
    projectId,
    AI_REQUESTS_EVENT_METRIC,
    'resourceId',
    dateRange,
    showUsage,
  )

  const usageTile = (
    label: string,
    query: typeof requestsQuery,
  ): OverviewStatTile => ({
    label,
    hint: t('24h'),
    value: query.isError
      ? '-'
      : formatAICount(sumUsageChartPoints(query.data?.chartPoints ?? [])),
    change: query.isError ? undefined : query.data?.changePercent,
    loading: isInitial(query),
  })

  // Cached tokens are part of the input: the tile is the share of it, `-`
  // when there was no input to share.
  const cachedShare = getAICachedInputShare(
    sumUsageChartPoints(cachedInputTokensQuery.data?.chartPoints ?? []),
    sumUsageChartPoints(inputTokensQuery.data?.chartPoints ?? []),
  )
  const cachedInputTile: OverviewStatTile = {
    label: t('Cached input'),
    hint: t('24h'),
    value:
      inputTokensQuery.isError ||
      cachedInputTokensQuery.isError ||
      cachedShare === null
        ? '-'
        : formatAICachedInputShare(cachedShare),
    loading: isInitial(inputTokensQuery) || isInitial(cachedInputTokensQuery),
  }

  const enabledProviders = providers.providers.filter(
    (provider) => provider.enabled,
  ).length

  const tiles: OverviewStatTile[] = [
    ...(showUsage
      ? [
          usageTile(t('Requests'), requestsQuery),
          usageTile(t('Input tokens'), inputTokensQuery),
          cachedInputTile,
          usageTile(t('Output tokens'), outputTokensQuery),
        ]
      : []),
    ...(canSeeGenerations
      ? [
          {
            label: t('Generations'),
            value: generations.error
              ? '-'
              : formatAIListTotal(generations.total),
            loading: generations.isLoading,
          },
        ]
      : []),
    ...(canSeeProviders
      ? [
          {
            label: t('Providers'),
            value: providers.error
              ? '-'
              : t('{enabled} of {total}')
                  .replace('{enabled}', enabledProviders.toLocaleString(getIntlLocale()))
                  .replace('{total}', providers.total.toLocaleString(getIntlLocale())),
            hint:
              !providers.error && enabledProviders > 0
                ? t('enabled')
                : undefined,
            loading: providers.isLoading,
          },
        ]
      : []),
    ...(canSeeGuardrails
      ? [
          {
            label: t('Guardrails'),
            value: guardrails.error
              ? '-'
              : guardrails.guardrails.length.toLocaleString(getIntlLocale()),
            loading: guardrails.isLoading,
          },
        ]
      : []),
  ]

  return (
    <div className="space-y-6">
      {tiles.length > 0 ? <OverviewStatTiles items={tiles} /> : null}

      {showUsage ? <UsageCard projectId={projectId} /> : null}

      {canSeeGenerations ? (
        <RecentGenerationsCard
          projectId={projectId}
          generations={generations.generations}
          total={generations.total}
          isLoading={generations.isLoading}
          error={generations.error}
          onRetry={() => void generations.refetch()}
          createDisabledTooltip={
            canCreateGenerations
              ? undefined
              : t("You don't have permission to create generations.")
          }
        />
      ) : null}

      <div className="grid items-stretch gap-6 lg:grid-cols-2">
        {showUsage ? (
          <TopModelsCard
            projectId={projectId}
            rows={modelsQuery.data ?? []}
            providers={providers.providers}
            canSeeGenerations={canSeeGenerations}
            isLoading={isInitial(modelsQuery)}
            error={modelsQuery.error}
            onRetry={() => void modelsQuery.refetch()}
          />
        ) : null}
        {canSeeProviders ? (
          <ProvidersCard
            projectId={projectId}
            providers={providers.providers}
            policy={dataPolicy.data}
            isLoading={providers.isLoading}
            error={providers.error}
            onRetry={() => void providers.refetch()}
          />
        ) : null}
        {canSeeGuardrails ? (
          <GuardrailsCard
            projectId={projectId}
            guardrails={guardrails.guardrails}
            isLoading={guardrails.isLoading}
            error={guardrails.error}
            onRetry={() => void guardrails.refetch()}
          />
        ) : null}
        {canSeeDataPolicy ? (
          <DataPolicyCard
            projectId={projectId}
            policy={dataPolicy.data}
            isLoading={dataPolicy.isLoading}
            error={dataPolicy.error}
            onRetry={() => void dataPolicy.refetch()}
          />
        ) : null}
        <RouterCard projectId={projectId} />
        <ConnectCard
          projectId={projectId}
          endpoint={getApiEndpoint(project?.region)}
          onConnect={
            projectConnect ? () => projectConnect.openConnect('ai') : undefined
          }
        />
      </div>
    </div>
  )
}
