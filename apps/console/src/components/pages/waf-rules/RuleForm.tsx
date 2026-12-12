import { useEffect, useState, type ReactNode } from 'react'
import { ID, WafRuleAction } from '@appwrite.io/console'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ConditionsBuilder } from '@/components/pages/projects/$projectId/firewall/_components/ConditionsBuilder'
import { PriorityHint } from '@/components/pages/projects/$projectId/firewall/_components/PriorityHint'
import { RuleActionBadge } from '@/components/pages/projects/$projectId/firewall/_components/RuleActionBadge'
import { RuleActionFields } from '@/components/pages/projects/$projectId/firewall/_components/RuleActionFields'
import { RuleSchedule } from '@/components/pages/projects/$projectId/firewall/_components/RuleSchedule'
import { Button } from '@/components/ui/button'
import { IdInput } from '@/components/ui/id-input'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NumberInput } from '@/components/ui/number-input'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import {
  FIREWALL_ACTION_FIELDS_DEFAULT,
  areFirewallActionFieldsValid,
  firewallActionFieldsFromRule,
  type FirewallActionFields,
  type FirewallCreatableAction,
} from '@/lib/firewall/actions'
import {
  areFirewallConditionsComplete,
  createEmptyConditionDraft,
  draftsFromParsedConditions,
  fitsConditionsBuilder,
  parseFirewallConditions,
  serializeFirewallConditions,
  type FirewallConditionDraft,
} from '@/lib/firewall/conditions'
import {
  isScheduleDraftComplete,
  isScheduleUnreadable,
  scheduleDraftFromRule,
  schedulePayload,
  scheduleUpdatePayload,
  todayIn,
  type FirewallScheduleDraft,
} from '@/lib/firewall/schedule'
import type { FirewallRule } from '@/lib/firewall/types'
import {
  useCreateConsoleWafRule,
  useUpdateConsoleWafRule,
  type UpdateConsoleWafRuleInput,
} from '@/lib/react-query/hooks/waf'
import { getUserTimeZone } from '@/lib/timezones'
import { getErrorMessage } from '@/lib/utils/error-formatting'

const DEFAULT_PRIORITY = 100

/** The action fields each action's update takes; the strategy is fixed once created. */
const UPDATABLE_ACTION_FIELDS: Partial<
  Record<string, (keyof FirewallActionFields)[]>
> = {
  [WafRuleAction.RateLimit]: ['limit', 'interval', 'key', 'maxBucketSize'],
  [WafRuleAction.Challenge]: [
    'challengeType',
    'difficulty',
    'ttl',
    'attempts',
    'attemptsInterval',
  ],
  [WafRuleAction.Redirect]: ['location', 'statusCode'],
}

export type RuleFormValues = {
  action: FirewallCreatableAction
  name: string
  description: string
  priority: number
  enabled: boolean
  /** Null when the stored conditions do not fit the builder and stay as they are. */
  conditions: FirewallConditionDraft[] | null
  actionFields: FirewallActionFields
  schedule: FirewallScheduleDraft
  /** The user removed a stored schedule the form cannot show. */
  removeUnreadableSchedule: boolean
}

/** What the form shows for `rule`, or for a new rule when there is none. */
export function ruleFormValues(
  rule: FirewallRule | null | undefined,
  timeZone: string = getUserTimeZone(),
): RuleFormValues {
  return {
    action:
      (rule?.action as FirewallCreatableAction | undefined) ??
      WafRuleAction.Deny,
    name: rule?.name ?? '',
    description: rule?.description ?? '',
    priority: rule?.priority ?? DEFAULT_PRIORITY,
    enabled: rule?.enabled ?? true,
    conditions: !rule
      ? [createEmptyConditionDraft()]
      : fitsConditionsBuilder(rule.conditions)
        ? draftsFromParsedConditions(parseFirewallConditions(rule.conditions))
        : null,
    actionFields: rule
      ? firewallActionFieldsFromRule(rule)
      : FIREWALL_ACTION_FIELDS_DEFAULT,
    schedule: scheduleDraftFromRule(
      rule?.schedule,
      timeZone,
      todayIn(timeZone),
    ),
    removeUnreadableSchedule: false,
  }
}

/** Only the fields the form changed, so the update leaves the rest as stored. */
export function ruleChanges(
  rule: FirewallRule,
  values: RuleFormValues,
): Omit<UpdateConsoleWafRuleInput, 'ruleId' | 'action'> {
  const changes: Omit<UpdateConsoleWafRuleInput, 'ruleId' | 'action'> = {}
  const name = values.name.trim()
  const description = values.description.trim()
  if (name !== rule.name) changes.name = name
  if (description !== (rule.description ?? '')) {
    changes.description = description
  }
  if (values.priority !== rule.priority) changes.priority = values.priority
  if (values.enabled !== rule.enabled) changes.enabled = values.enabled
  if (values.conditions) {
    const next = serializeFirewallConditions(values.conditions)
    const stored = serializeFirewallConditions(
      draftsFromParsedConditions(parseFirewallConditions(rule.conditions)),
    )
    if (JSON.stringify(next) !== JSON.stringify(stored)) {
      changes.conditions = next
    }
  }

  const storedFields = firewallActionFieldsFromRule(rule)
  const fields = {
    ...values.actionFields,
    location: values.actionFields.location.trim(),
  }
  for (const key of UPDATABLE_ACTION_FIELDS[rule.action] ?? []) {
    if (key === 'maxBucketSize' && fields.strategy !== 'tokenBucket') continue
    if (fields[key] !== storedFields[key]) {
      Object.assign(changes, { [key]: fields[key] })
    }
  }

  const storedSchedule = scheduleDraftFromRule(
    rule.schedule,
    values.schedule.timezone,
    values.schedule.anchor,
  )
  const removesUnreadable =
    values.removeUnreadableSchedule && isScheduleUnreadable(rule.schedule)
  if (
    removesUnreadable ||
    JSON.stringify(schedulePayload(values.schedule)) !==
      JSON.stringify(schedulePayload(storedSchedule))
  ) {
    const schedule = scheduleUpdatePayload(
      values.schedule,
      rule.schedule,
      values.removeUnreadableSchedule,
    )
    if (schedule !== undefined) changes.schedule = schedule
  }
  return changes
}

interface RuleFormProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** The rule to edit; leave out to create one. */
  rule?: FirewallRule | null
}

export function RuleForm({ open, onOpenChange, rule }: RuleFormProps) {
  const createMutation = useCreateConsoleWafRule()
  const updateMutation = useUpdateConsoleWafRule()
  const isPending = createMutation.isPending || updateMutation.isPending

  const [ruleId, setRuleId] = useState<string | undefined>()
  const [values, setValues] = useState(() => ruleFormValues(rule))
  const set = (patch: Partial<RuleFormValues>) =>
    setValues((current) => ({ ...current, ...patch }))

  useEffect(() => {
    if (!open) return
    setRuleId(undefined)
    setValues(ruleFormValues(rule))
  }, [open, rule])

  const { action, conditions, actionFields } = values
  const changes = rule ? ruleChanges(rule, values) : null
  const canSubmit =
    values.name.trim().length > 0 &&
    (!conditions || areFirewallConditionsComplete(conditions, 'api')) &&
    areFirewallActionFieldsValid(action, actionFields, {
      resourceType: 'api',
      passwordRequired: true,
    }) &&
    isScheduleDraftComplete(values.schedule) &&
    (!changes || Object.keys(changes).length > 0)

  const handleSubmit = async () => {
    if (!canSubmit) return
    try {
      if (rule) {
        await updateMutation.mutateAsync({
          ruleId: rule.$id,
          action: rule.action,
          // Never sent on update; says whether a max bucket size applies.
          strategy: actionFields.strategy,
          ...changes,
        })
        toast.success('Console WAF rule updated')
      } else {
        await createMutation.mutateAsync({
          ruleId: ruleId ?? ID.unique(),
          action,
          name: values.name.trim(),
          description: values.description.trim() || undefined,
          priority: values.priority,
          enabled: values.enabled,
          conditions: serializeFirewallConditions(conditions ?? []),
          ...actionFields,
          location: actionFields.location.trim(),
          schedule: schedulePayload(values.schedule),
        })
        toast.success('Console WAF rule created')
      }
      onOpenChange(false)
    } catch (error) {
      toast.error(
        getErrorMessage(
          error as Error,
          rule
            ? 'Failed to update console WAF rule'
            : 'Failed to create console WAF rule',
        ),
      )
    }
  }

  // Deny and bypass take no settings beyond the conditions.
  const actionExtras =
    action === WafRuleAction.Deny || action === WafRuleAction.Bypass ? null : (
      <RuleActionFields
        action={action}
        value={actionFields}
        onChange={(next) => set({ actionFields: next })}
        idPrefix="console-waf-rule"
        disabled={isPending}
        strategyReadOnly={!!rule}
        passwordUnavailable
        hasStoredPassword={false}
      />
    )

  return (
    <BaseDrawer
      open={open}
      onOpenChange={onOpenChange}
      title={rule ? 'Update console WAF rule' : 'Create console WAF rule'}
      description="Applies to every request the console receives."
      maxWidth="sm:max-w-xl"
    >
      <>
        <div className="border-t border-border shrink-0" />
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="min-h-0 flex-1 overflow-y-auto">
            <div className="space-y-5 px-6 py-6">
              <div className="space-y-2">
                <Label htmlFor="console-waf-rule-name">Rule name</Label>
                <Input
                  id="console-waf-rule-name"
                  value={values.name}
                  onChange={(e) => set({ name: e.target.value })}
                  placeholder="e.g. Block sign-ups from bot proxy ASNs"
                  disabled={isPending}
                />
                {rule ? (
                  <p className="font-mono text-[12px] text-muted-foreground">
                    {rule.$id}
                  </p>
                ) : (
                  <IdInput
                    id="console-waf-rule-id"
                    value={ruleId}
                    onChange={setRuleId}
                    disabled={isPending}
                  />
                )}
              </div>

              <div className="space-y-2">
                <Label htmlFor="console-waf-rule-description">
                  Description
                </Label>
                <Textarea
                  id="console-waf-rule-description"
                  value={values.description}
                  onChange={(e) => set({ description: e.target.value })}
                  placeholder="Optional description of what this rule does"
                  rows={2}
                  disabled={isPending}
                />
              </div>

              {conditions ? (
                <ConditionsBuilder
                  conditions={conditions}
                  onChange={(next) =>
                    setValues((current) => ({
                      ...current,
                      conditions:
                        typeof next === 'function'
                          ? next(current.conditions ?? [])
                          : next,
                    }))
                  }
                  resourceType="api"
                  action={action}
                  onActionChange={
                    rule ? undefined : (next) => set({ action: next })
                  }
                  actionReadOnly={!!rule}
                  actionExtras={actionExtras}
                  premiumGeoEnabled
                  disabled={isPending}
                />
              ) : (
                <StoredConditions rule={rule!} actionExtras={actionExtras} />
              )}

              <div className="space-y-2">
                <Label
                  htmlFor="console-waf-rule-priority"
                  className="inline-flex items-center gap-1.5"
                >
                  Priority
                  <PriorityHint />
                </Label>
                <NumberInput
                  id="console-waf-rule-priority"
                  min={0}
                  value={values.priority}
                  onValueChange={(priority) => set({ priority })}
                  disabled={isPending}
                />
              </div>

              <RuleSchedule
                value={values.schedule}
                onChange={(schedule) => set({ schedule })}
                disabled={isPending}
                unreadable={
                  rule && isScheduleUnreadable(rule.schedule)
                    ? {
                        removed: values.removeUnreadableSchedule,
                        onRemove: () => set({ removeUnreadableSchedule: true }),
                      }
                    : undefined
                }
              />

              <div className="flex items-center justify-between rounded-lg border border-border px-4 py-3">
                <div>
                  <p className="text-[13px] font-medium text-foreground">
                    Enabled
                  </p>
                  <p className="mt-0.5 text-[12px] text-muted-foreground">
                    Disabled rules stay stored but are not enforced.
                  </p>
                </div>
                <Switch
                  checked={values.enabled}
                  onCheckedChange={(enabled) => set({ enabled })}
                  disabled={isPending}
                  aria-label="Enabled"
                />
              </div>
            </div>
          </div>

          <div className="flex shrink-0 items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
            <Button onClick={handleSubmit} disabled={!canSubmit || isPending}>
              {rule ? 'Update' : 'Create'}
            </Button>
            <Button
              variant="outline"
              onClick={() => onOpenChange(false)}
              disabled={isPending}
            >
              Cancel
            </Button>
          </div>
        </div>
      </>
    </BaseDrawer>
  )
}

/** Read-only view of conditions the builder cannot hold without changing them. */
function StoredConditions({
  rule,
  actionExtras,
}: {
  rule: FirewallRule
  /** The action's own fields, still editable. */
  actionExtras: ReactNode
}) {
  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card">
      <div className="flex items-start justify-between gap-3 border-b border-border px-5 py-3.5">
        <div>
          <h3 className="text-[14px] font-semibold text-foreground">
            Conditions
          </h3>
          <p className="mt-1 text-[12px] text-muted-foreground">
            These conditions use groups, or several values on an operator that
            takes one, which the editor cannot show. Saving keeps them
            unchanged.
          </p>
        </div>
        <RuleActionBadge action={rule.action} />
      </div>
      <pre className="max-h-72 overflow-auto px-5 py-4 font-mono text-[12px] text-foreground">
        {JSON.stringify(rule.conditions, null, 2)}
      </pre>
      {actionExtras ? (
        <div className="border-t border-border px-5 py-4">{actionExtras}</div>
      ) : null}
    </div>
  )
}
