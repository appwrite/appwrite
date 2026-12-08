import { useState } from 'react'
import { useNavigate, useParams } from '@tanstack/react-router'
import { WafRuleAction } from '@appwrite.io/console'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { NumberInput } from '@/components/ui/number-input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { Switch } from '@/components/ui/switch'
import { IdInput } from '@/components/ui/id-input'
import { ConditionsBuilder } from '../_components/ConditionsBuilder'
import { PriorityHint } from '../_components/PriorityHint'
import { RuleImpactPreview } from '../_components/RuleImpactPreview'
import { RuleSchedule } from '../_components/RuleSchedule'
import { RuleActionFields } from '../_components/RuleActionFields'
import { useCreateFirewallRule } from '@/lib/react-query/hooks'
import {
  FIREWALL_ACTION_FIELDS_DEFAULT,
  areFirewallActionFieldsValid,
  type FirewallCreatableAction,
} from '@/lib/firewall/actions'
import {
  areFirewallConditionsComplete,
  createEmptyConditionDraft,
  firewallTabPath,
  parseFirewallListSearch,
  serializeFirewallConditions,
  type FirewallConditionDraft,
  type FirewallResourceSelection,
} from '@/lib/firewall/conditions'
import {
  defaultScheduleDraft,
  isScheduleDraftComplete,
  schedulePayload,
  todayIn,
} from '@/lib/firewall/schedule'
import { draftsFromUsageFilterMap } from '@/lib/firewall/usage'
import { getUserTimeZone } from '@/lib/timezones'
import { queryParamToMap } from '@/lib/table-filters'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { toast } from 'sonner'
import { Route } from '@/routes/_public/projects.$projectId.firewall.create'

function initialConditionsFromSearch(
  query: string | undefined,
): FirewallConditionDraft[] {
  if (!query) return [createEmptyConditionDraft()]
  return (
    draftsFromUsageFilterMap(queryParamToMap(query)) ?? [
      createEmptyConditionDraft(),
    ]
  )
}

const DEFAULT_FORM = {
  name: '',
  description: '',
  action: WafRuleAction.Deny as FirewallCreatableAction,
  priority: 100,
  enabled: true,
}

export function View() {
  const t = useT()
  const navigate = useNavigate()
  const { projectId } = useParams({ strict: false })
  const {
    resourceType: initialResourceType,
    resourceId: initialResourceId,
    query: initialQuery,
  } = Route.useSearch()
  // The Firewall tab that opened the wizard sets the scope; it cannot change.
  const scope: FirewallResourceSelection = parseFirewallListSearch({
    resourceType: initialResourceType,
    resourceId: initialResourceId,
  }) ?? { resourceType: 'api' }
  const resourceId = scope.resourceType === 'api' ? undefined : scope.resourceId
  // Password challenges apply to sites and functions only.
  const passwordUnavailable = scope.resourceType === 'api'
  const createMutation = useCreateFirewallRule(projectId)
  const [ruleId, setRuleId] = useState<string | undefined>()
  const [form, setForm] = useState(DEFAULT_FORM)
  const [actionFields, setActionFields] = useState(
    FIREWALL_ACTION_FIELDS_DEFAULT,
  )
  const [conditions, setConditions] = useState<FirewallConditionDraft[]>(() =>
    initialConditionsFromSearch(initialQuery),
  )
  const [schedule, setSchedule] = useState(() => {
    const timeZone = getUserTimeZone()
    return defaultScheduleDraft(timeZone, todayIn(timeZone))
  })

  const canSubmit =
    form.name.trim().length > 0 &&
    areFirewallConditionsComplete(conditions, scope.resourceType) &&
    areFirewallActionFieldsValid(form.action, actionFields, {
      resourceType: scope.resourceType,
      passwordRequired: true,
    }) &&
    isScheduleDraftComplete(schedule)

  const handleClose = () => {
    navigate({ to: firewallTabPath(projectId!, scope) })
  }

  const handleSubmit = async () => {
    if (!canSubmit || !projectId) return
    try {
      await createMutation.mutateAsync({
        ruleId,
        action: form.action,
        resourceType: scope.resourceType,
        resourceId,
        name: form.name.trim(),
        description: form.description.trim() || undefined,
        priority: form.priority,
        enabled: form.enabled,
        conditions: serializeFirewallConditions(conditions),
        ...actionFields,
        location: actionFields.location.trim(),
        schedule: schedulePayload(schedule),
      })
      toast.success(t('Firewall rule created'))
      handleClose()
    } catch (error) {
      toast.error(
        getErrorMessage(error as Error, t('Failed to create firewall rule')),
      )
    }
  }

  // Deny and bypass take no settings beyond the conditions.
  const actionExtras =
    form.action === WafRuleAction.Deny ||
    form.action === WafRuleAction.Bypass ? null : (
      <RuleActionFields
        action={form.action}
        value={actionFields}
        onChange={setActionFields}
        idPrefix="firewall"
        passwordUnavailable={passwordUnavailable}
        hasStoredPassword={false}
      />
    )

  return (
    <WizardLayout
      title={t('Create firewall rule')}
      onClose={handleClose}
      fullscreen
      footerAlign="right"
      sidebar={
        <RuleImpactPreview
          conditions={conditions}
          action={form.action}
          resourceType={scope.resourceType}
          resourceId={resourceId}
          rateLimit={actionFields}
        />
      }
      footer={
        <>
          <Button
            variant="outline"
            onClick={handleClose}
            disabled={createMutation.isPending}
          >
            {t('Cancel')}
          </Button>
          <Button
            onClick={handleSubmit}
            disabled={!canSubmit || createMutation.isPending}
          >
            {t('Create rule')}
          </Button>
        </>
      }
    >
      <div className="space-y-5">
        <div className="grid gap-4 sm:grid-cols-2">
          <div className="space-y-2 sm:col-span-2">
            <Label htmlFor="firewall-rule-name">{t('Rule name')}</Label>
            <Input
              id="firewall-rule-name"
              value={form.name}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
              placeholder={t('e.g., Deny suspicious IPs')}
            />
          </div>

          <div className="space-y-2 sm:col-span-2">
            <Label htmlFor="firewall-rule-description">
              {t('Description')}
            </Label>
            <Textarea
              id="firewall-rule-description"
              value={form.description}
              onChange={(e) =>
                setForm({ ...form, description: e.target.value })
              }
              placeholder={t('Optional description of what this rule does')}
              rows={2}
            />
          </div>
        </div>

        <ConditionsBuilder
          conditions={conditions}
          onChange={setConditions}
          resourceType={scope.resourceType}
          action={form.action}
          onActionChange={(next) => setForm({ ...form, action: next })}
          actionExtras={actionExtras}
        />

        <div className="space-y-2">
          <Label className="inline-flex items-center gap-1.5">
            {t('Priority')}
            <PriorityHint />
          </Label>
          <NumberInput
            min={0}
            value={form.priority}
            onValueChange={(priority) => setForm({ ...form, priority })}
          />
        </div>

        <div className="space-y-2">
          <Label>{t('Rule ID')}</Label>
          <IdInput value={ruleId} onChange={setRuleId} />
        </div>

        <RuleSchedule value={schedule} onChange={setSchedule} />

        <div className="flex items-center justify-between rounded-lg border border-border px-4 py-3">
          <div>
            <p className="text-[13px] font-medium text-foreground">
              {t('Enabled')}
            </p>
            <p className="mt-0.5 text-[12px] text-muted-foreground">
              {t('Rule will be active immediately')}
            </p>
          </div>
          <Switch
            checked={form.enabled}
            onCheckedChange={(enabled) => setForm({ ...form, enabled })}
          />
        </div>
      </div>
    </WizardLayout>
  )
}
