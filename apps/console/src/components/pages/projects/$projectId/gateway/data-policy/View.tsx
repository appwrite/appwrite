import { useEffect, useState, type ReactNode } from 'react'
import { useParams } from '@tanstack/react-router'
import { AlertCircle } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import type { AIDataPolicy, AIRegion } from '@/lib/appwrite/ai'
import { canWriteAIDataPolicy } from '@/lib/console-access-checks'
import { AI_REGIONS, DEFAULT_AI_DATA_POLICY } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import {
  useAIDataPolicy,
  useOrganizationScopes,
  useProject,
  useUpdateAIDataPolicy,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { AIPlanGate, useProjectSupportsAI } from '../../shared/AIPlanGate'
import { GatewayServiceHeader } from '../_components/GatewayServiceHeader'

/** What one card changes. Only the changed field is sent. */
type AIDataPolicyChange = {
  retention?: boolean
  regions?: AIRegion[]
  training?: boolean
}

const ALL_REGION_IDS: AIRegion[] = AI_REGIONS.map((region) => region.id)

/** The same regions in any order are the same choice. */
function regionsKey(regions: AIRegion[]): string {
  return [...regions].sort().join(',')
}

export function View() {
  const { projectId } = useParams({ strict: false }) as { projectId: string }
  const {
    supportsAI,
    isLoading: planLoading,
    organizationId,
  } = useProjectSupportsAI(projectId)

  let body: ReactNode = null
  if (!planLoading) {
    body = supportsAI ? (
      <DataPolicySettings projectId={projectId} />
    ) : (
      // The API refuses the policy on a plan without AI, so nothing is asked for.
      <AIPlanGate organizationId={organizationId}>
        <div className="p-4 sm:p-6">
          <DataPolicyCards
            policy={DEFAULT_AI_DATA_POLICY}
            disabled
            isSaving={false}
            onSave={() => {}}
          />
        </div>
      </AIPlanGate>
    )
  }

  return (
    <div className="flex flex-col">
      <GatewayServiceHeader
        projectId={projectId}
        activeTab="data-policy"
        hideToolbar
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
        {body}
      </div>
    </div>
  )
}

/** Reads and saves the policy. Rendered only on a plan with AI. */
function DataPolicySettings({ projectId }: { projectId: string }) {
  const t = useT()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteAIDataPolicy(access, features)
  const {
    data: policy,
    error,
    isFetching,
    refetch,
  } = useAIDataPolicy(projectId)
  const updatePolicy = useUpdateAIDataPolicy(projectId)

  const handleSave = (change: AIDataPolicyChange) => {
    updatePolicy.mutate(change, {
      onSuccess: () => {
        toast.success(t('Data policy updated'))
      },
      onError: (updateError: Error) => {
        toast.error(getErrorMessage(updateError))
      },
    })
  }

  if (!policy) {
    // Still loading: the route loader has asked for the policy already.
    if (!error) return null
    return (
      <div className="flex items-center justify-center rounded-lg border border-border bg-card px-6 py-12">
        <div className="max-w-lg text-center">
          <AlertCircle className="mx-auto h-5 w-5 text-muted-foreground" />
          <p className="mt-3 text-[14px] font-medium text-foreground">
            {t('Failed to load the data policy')}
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
  }

  return (
    <DataPolicyCards
      policy={policy}
      disabled={!canWrite}
      disabledReason={
        canWrite
          ? undefined
          : t("You don't have permission to update the data policy.")
      }
      isSaving={updatePolicy.isPending}
      onSave={handleSave}
    />
  )
}

type DataPolicyCardsProps = {
  policy: Pick<AIDataPolicy, 'retention' | 'regions' | 'training'>
  /** Controls can't be changed: no permission, or the preview behind the plan gate. */
  disabled: boolean
  /** Why, as a tooltip on the controls. */
  disabledReason?: string
  /** One update at a time: every card waits while one saves. */
  isSaving: boolean
  onSave: (change: AIDataPolicyChange) => void
}

function DataPolicyCards({
  policy,
  disabled,
  disabledReason,
  isSaving,
  onSave,
}: DataPolicyCardsProps) {
  const t = useT()
  const [introBefore, introAfter = ''] = t(
    'The data policy decides which models the generations of this project may use, by what each model or provider declares about the data it is sent. It covers Appwrite models and your own providers. A blocked model answers with this error before anything is sent: {code}.',
  ).split('{code}')

  return (
    <div className="space-y-6">
      <p className="text-[13px] leading-relaxed text-muted-foreground">
        {introBefore}
        <code dir="ltr" className="rounded bg-muted px-1 py-0.5 text-[12px]">
          ai_data_policy_blocked
        </code>
        {introAfter}
      </p>

      <DataPolicySwitchCard
        title={t('Data retention')}
        description={t(
          'Decide whether generations may use models that keep requests and answers after the request ends.',
        )}
        switchId="ai-data-policy-retention"
        switchLabel={t('Allow models that keep request data')}
        currentEnabled={policy.retention}
        disabled={disabled}
        disabledReason={disabledReason}
        isSaving={isSaving}
        onSave={(retention) => onSave({ retention })}
      />

      <DataPolicySwitchCard
        title={t('Model training')}
        description={t(
          'Decide whether generations may use models that may train on the data they are sent.',
        )}
        switchId="ai-data-policy-training"
        switchLabel={t('Allow models that may train on request data')}
        currentEnabled={policy.training}
        disabled={disabled}
        disabledReason={disabledReason}
        isSaving={isSaving}
        onSave={(training) => onSave({ training })}
      />

      <DataPolicyRegionsCard
        currentRegions={policy.regions}
        disabled={disabled}
        disabledReason={disabledReason}
        isSaving={isSaving}
        onSave={(regions) => onSave({ regions })}
      />
    </div>
  )
}

type DataPolicySwitchCardProps = {
  title: string
  description: string
  switchId: string
  switchLabel: string
  currentEnabled: boolean
  disabled: boolean
  disabledReason?: string
  isSaving: boolean
  onSave: (enabled: boolean) => void
}

/**
 * The markup of `PolicySwitchCard` (auth/policies/EmailPoliciesCard.tsx), which
 * can't be disabled with a reason and saves through a mutation of its own.
 */
function DataPolicySwitchCard({
  title,
  description,
  switchId,
  switchLabel,
  currentEnabled,
  disabled,
  disabledReason,
  isSaving,
  onSave,
}: DataPolicySwitchCardProps) {
  const t = useT()
  const [enabled, setEnabled] = useState(currentEnabled)

  // Follows the saved value: after an update, and when the policy is read again.
  useEffect(() => {
    setEnabled(currentEnabled)
  }, [currentEnabled])

  const hasChanges = enabled !== currentEnabled

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">{title}</h3>
        <p className="text-[13px] text-muted-foreground mt-2">{description}</p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <Tooltip>
          <TooltipTrigger asChild>
            <div className="inline-flex items-center gap-3">
              <Switch
                id={switchId}
                checked={enabled}
                onCheckedChange={setEnabled}
                disabled={disabled || isSaving}
              />
              <Label
                htmlFor={switchId}
                className="text-[13px] text-foreground cursor-pointer"
              >
                {switchLabel}
              </Label>
            </div>
          </TooltipTrigger>
          {disabledReason ? (
            <TooltipContent className="max-w-xs text-[13px]">
              {disabledReason}
            </TooltipContent>
          ) : null}
        </Tooltip>
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={!hasChanges || disabled || isSaving}
          onClick={() => onSave(enabled)}
        >
          {t('Update')}
        </Button>
      </div>
    </div>
  )
}

type DataPolicyRegionsCardProps = {
  currentRegions: AIRegion[]
  disabled: boolean
  disabledReason?: string
  isSaving: boolean
  onSave: (regions: AIRegion[]) => void
}

/**
 * Regions as the API has them: an empty list allows any region, and models
 * that declare none. The card shows that as every region checked, so nothing
 * looks blocked on a project that never set the policy.
 */
function DataPolicyRegionsCard({
  currentRegions,
  disabled,
  disabledReason,
  isSaving,
  onSave,
}: DataPolicyRegionsCardProps) {
  const t = useT()
  const [regions, setRegions] = useState<AIRegion[]>(currentRegions)
  const currentKey = regionsKey(currentRegions)
  const [syncedKey, setSyncedKey] = useState(currentKey)

  // Follows the saved regions. Keyed by their content: saving another card
  // returns the same regions in a new array, and must not undo a choice here.
  if (syncedKey !== currentKey) {
    setSyncedKey(currentKey)
    setRegions(currentRegions)
  }

  const hasChanges = regionsKey(regions) !== currentKey
  const anyRegion = regions.length === 0

  const handleToggle = (regionId: AIRegion, checked: boolean) => {
    setRegions((current) => {
      const selected = current.length === 0 ? ALL_REGION_IDS : current
      const next = ALL_REGION_IDS.filter((id) =>
        id === regionId ? checked : selected.includes(id),
      )
      // The last region stays: a policy can't allow no region at all.
      if (next.length === 0) return current
      // Every region checked is the API's "any region".
      return next.length === ALL_REGION_IDS.length ? [] : next
    })
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Regions')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            'Limit generations to models that run in the regions you check. With every region checked, any model may be used.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4">
          {AI_REGIONS.map((region) => {
            const checked = anyRegion || regions.includes(region.id)
            const isLastChecked = regions.length === 1 && checked
            const reason =
              disabledReason ??
              (isLastChecked
                ? t('At least one region must stay allowed')
                : undefined)
            const checkboxId = `ai-data-policy-region-${region.id}`
            return (
              <Tooltip key={region.id}>
                <TooltipTrigger asChild>
                  <label
                    htmlFor={checkboxId}
                    className="flex cursor-pointer items-center gap-3 rounded-lg border border-border px-3 py-2.5 text-[13px] text-foreground has-[button:disabled]:cursor-not-allowed has-[button:disabled]:opacity-60"
                  >
                    <Checkbox
                      id={checkboxId}
                      checked={checked}
                      disabled={disabled || isSaving || isLastChecked}
                      onCheckedChange={(next) =>
                        handleToggle(region.id, next === true)
                      }
                    />
                    <span className="min-w-0 flex-1 truncate">
                      {t(region.label)}
                    </span>
                    <code className="shrink-0 font-mono text-[12px] text-muted-foreground">
                      {region.id}
                    </code>
                  </label>
                </TooltipTrigger>
                {reason ? (
                  <TooltipContent className="max-w-xs text-[13px]">
                    {reason}
                  </TooltipContent>
                ) : null}
              </Tooltip>
            )
          })}
        </div>
        <p className="mt-3 text-[13px] text-muted-foreground">
          {anyRegion
            ? t(
                'Models may run in any region, including models that do not declare one.',
              )
            : t(
                'Only models that run in the checked regions are allowed. Models that do not declare a region are blocked.',
              )}
        </p>
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={!hasChanges || disabled || isSaving}
          onClick={() => onSave(regions)}
        >
          {t('Update')}
        </Button>
      </div>
    </div>
  )
}
