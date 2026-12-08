import { useEffect, useState } from 'react'
import { WafRuleAction } from '@appwrite.io/console'
import type { FirewallRule } from '@/lib/firewall/types'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { NumberInput } from '@/components/ui/number-input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { Switch } from '@/components/ui/switch'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { ConditionsBuilder } from './ConditionsBuilder'
import { PriorityHint } from './PriorityHint'
import { FunctionSelector } from '@/components/global/shared/FunctionSelector'
import { SiteSelector } from '@/components/global/shared/SiteSelector'
import { RuleImpactPreview } from './RuleImpactPreview'
import { RuleSchedule } from './RuleSchedule'
import { RuleActionFields } from './RuleActionFields'
import { useUpdateFirewallRule } from '@/lib/react-query/hooks'
import {
  FIREWALL_ACTION_FIELDS_DEFAULT,
  areFirewallActionFieldsValid,
  firewallActionFieldsFromRule,
  getRuleChallenge,
  type FirewallCreatableAction,
} from '@/lib/firewall/actions'
import {
  FIREWALL_RESOURCE_TYPES,
  areFirewallConditionsComplete,
  createEmptyConditionDraft,
  draftsFromParsedConditions,
  parseFirewallConditions,
  serializeFirewallConditions,
  type FirewallConditionDraft,
  type FirewallResourceType,
} from '@/lib/firewall/conditions'
import {
  defaultScheduleDraft,
  isScheduleDraftComplete,
  scheduleDraftFromRule,
  isScheduleUnreadable,
  scheduleUpdatePayload,
  todayIn,
} from '@/lib/firewall/schedule'
import { getUserTimeZone } from '@/lib/timezones'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { toast } from 'sonner'

interface UpdateRuleProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  rule: FirewallRule | null
}

export function UpdateRule({
  open,
  onOpenChange,
  projectId,
  rule,
}: UpdateRuleProps) {
  const t = useT()
  const updateMutation = useUpdateFirewallRule(projectId)
  const [name, setName] = useState('')
  const [description, setDescription] = useState('')
  const [resourceType, setResourceType] = useState<FirewallResourceType>('api')
  const [resourceId, setResourceId] = useState('')
  const [priority, setPriority] = useState(100)
  const [enabled, setEnabled] = useState(true)
  const [actionFields, setActionFields] = useState(
    FIREWALL_ACTION_FIELDS_DEFAULT,
  )
  const [conditions, setConditions] = useState<FirewallConditionDraft[]>([
    createEmptyConditionDraft(),
  ])
  const [schedule, setSchedule] = useState(() =>
    defaultScheduleDraft('UTC', todayIn('UTC')),
  )

  const [removeUnreadableSchedule, setRemoveUnreadableSchedule] =
    useState(false)

  useEffect(() => {
    if (!open || !rule) return
    setName(rule.name)
    setDescription(rule.description || '')
    setResourceType((rule.resourceType as FirewallResourceType) || 'api')
    setResourceId(rule.resourceId || '')
    setPriority(rule.priority)
    setEnabled(rule.enabled)
    setActionFields(firewallActionFieldsFromRule(rule))
    setConditions(
      draftsFromParsedConditions(parseFirewallConditions(rule.conditions)),
    )
    const timeZone = getUserTimeZone()
    setRemoveUnreadableSchedule(false)
    setSchedule(
      scheduleDraftFromRule(rule.schedule, timeZone, todayIn(timeZone)),
    )
  }, [open, rule])

  if (!rule) return null

  const action = String(rule.action) as FirewallCreatableAction
  const needsResourceId = resourceType !== 'api'
  const isPasswordChallenge =
    action === WafRuleAction.Challenge &&
    actionFields.challengeType === 'password'
  // A rule that already has a password keeps it when the field is left empty.
  const hasStoredPassword = getRuleChallenge(rule)?.challengeType === 'password'
  const canSubmit =
    name.trim().length > 0 &&
    (!needsResourceId || resourceId.trim().length > 0) &&
    areFirewallConditionsComplete(conditions, resourceType) &&
    areFirewallActionFieldsValid(action, actionFields, {
      resourceType,
      passwordRequired: !hasStoredPassword,
    }) &&
    isScheduleDraftComplete(schedule)

  // A stored schedule the form cannot show is kept on save unless the user removes it.
  const hasUnreadableSchedule = isScheduleUnreadable(rule.schedule)

  const handleSubmit = async () => {
    if (!canSubmit) return
    try {
      await updateMutation.mutateAsync({
        ruleId: rule.$id,
        action: rule.action,
        resourceType,
        resourceId: needsResourceId ? resourceId.trim() : '',
        name: name.trim(),
        description: description.trim(),
        priority,
        enabled,
        conditions: serializeFirewallConditions(conditions),
        ...actionFields,
        location: actionFields.location.trim(),
        schedule: scheduleUpdatePayload(
          schedule,
          rule.schedule,
          removeUnreadableSchedule,
        ),
      })
      toast.success(t('Firewall rule updated'))
      onOpenChange(false)
    } catch (error) {
      toast.error(
        getErrorMessage(error as Error, t('Failed to update firewall rule')),
      )
    }
  }

  // Deny and bypass take no settings beyond the conditions.
  const actionExtras =
    action === WafRuleAction.Deny || action === WafRuleAction.Bypass ? null : (
      <RuleActionFields
        action={action}
        value={actionFields}
        onChange={setActionFields}
        idPrefix="update-firewall"
        disabled={updateMutation.isPending}
        strategyReadOnly
        passwordUnavailable={resourceType === 'api'}
        hasStoredPassword={hasStoredPassword}
      />
    )

  return (
    <BaseDrawer
      open={open}
      onOpenChange={onOpenChange}
      title={t('Update firewall rule')}
      description={t('Modify the rule configuration and conditions.')}
      maxWidth="sm:max-w-xl"
    >
      <>
        <div className="border-t border-border shrink-0" />
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="min-h-0 flex-1 overflow-y-auto">
            <div className="space-y-5 px-6 py-6">
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="space-y-2 sm:col-span-2">
                  <Label htmlFor="update-firewall-rule-name">
                    {t('Rule name')}
                  </Label>
                  <Input
                    id="update-firewall-rule-name"
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder={t('e.g., Deny suspicious IPs')}
                    disabled={updateMutation.isPending}
                  />
                </div>

                <div className="space-y-2 sm:col-span-2">
                  <Label htmlFor="update-firewall-rule-description">
                    {t('Description')}
                  </Label>
                  <Textarea
                    id="update-firewall-rule-description"
                    value={description}
                    onChange={(e) => setDescription(e.target.value)}
                    placeholder={t(
                      'Optional description of what this rule does',
                    )}
                    rows={2}
                    disabled={updateMutation.isPending}
                  />
                </div>
              </div>

              <div className="space-y-3">
                <div className="space-y-2">
                  <Label>{t('Resource type')}</Label>
                  <Select
                    value={resourceType}
                    disabled={updateMutation.isPending}
                    onValueChange={(value) => {
                      setResourceType(value as FirewallResourceType)
                      setResourceId('')
                    }}
                  >
                    <SelectTrigger className="h-9 w-full">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {FIREWALL_RESOURCE_TYPES.map((resource) => (
                        <SelectItem
                          key={resource.value}
                          value={resource.value}
                          disabled={
                            resource.value === 'api' && isPasswordChallenge
                          }
                        >
                          {t(resource.label)}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>

                {needsResourceId ? (
                  <div className="space-y-2">
                    <Label>{t('Resource ID')}</Label>
                    {resourceType === 'functions' ? (
                      <FunctionSelector
                        projectId={projectId}
                        value={resourceId}
                        onValueChange={setResourceId}
                        disabled={updateMutation.isPending}
                        triggerClassName="w-full justify-between font-normal"
                      />
                    ) : (
                      <SiteSelector
                        projectId={projectId}
                        value={resourceId}
                        onValueChange={setResourceId}
                        disabled={updateMutation.isPending}
                        triggerClassName="w-full justify-between font-normal"
                      />
                    )}
                  </div>
                ) : null}
              </div>

              <ConditionsBuilder
                conditions={conditions}
                onChange={setConditions}
                resourceType={resourceType}
                action={action}
                actionReadOnly
                actionExtras={actionExtras}
                disabled={updateMutation.isPending}
              />

              <div className="space-y-2">
                <Label
                  htmlFor="update-firewall-priority"
                  className="inline-flex items-center gap-1.5"
                >
                  {t('Priority')}
                  <PriorityHint />
                </Label>
                <NumberInput
                  id="update-firewall-priority"
                  min={0}
                  value={priority}
                  onValueChange={setPriority}
                  disabled={updateMutation.isPending}
                />
              </div>

              <RuleSchedule
                value={schedule}
                onChange={setSchedule}
                disabled={updateMutation.isPending}
                unreadable={
                  hasUnreadableSchedule
                    ? {
                        removed: removeUnreadableSchedule,
                        onRemove: () => setRemoveUnreadableSchedule(true),
                      }
                    : undefined
                }
              />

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
                  checked={enabled}
                  onCheckedChange={setEnabled}
                  disabled={updateMutation.isPending}
                />
              </div>

              <RuleImpactPreview
                conditions={conditions}
                action={action}
                resourceType={resourceType}
                resourceId={resourceId}
                showActivity
                rateLimit={actionFields}
              />
            </div>
          </div>

          <div className="flex shrink-0 items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
            <Button
              onClick={handleSubmit}
              disabled={!canSubmit || updateMutation.isPending}
            >
              {t('Update')}
            </Button>
            <Button
              variant="outline"
              onClick={() => onOpenChange(false)}
              disabled={updateMutation.isPending}
            >
              {t('Cancel')}
            </Button>
          </div>
        </div>
      </>
    </BaseDrawer>
  )
}
