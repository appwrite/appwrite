import { useEffect, useState } from 'react'
import { ID, WafRuleAction } from '@appwrite.io/console'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ConditionsBuilder } from '@/components/pages/projects/$projectId/firewall/_components/ConditionsBuilder'
import { PriorityHint } from '@/components/pages/projects/$projectId/firewall/_components/PriorityHint'
import { RuleActionBadge } from '@/components/pages/projects/$projectId/firewall/_components/RuleActionBadge'
import { Button } from '@/components/ui/button'
import { IdInput } from '@/components/ui/id-input'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NumberInput } from '@/components/ui/number-input'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import type { FirewallCreatableAction } from '@/lib/firewall/actions'
import {
  areFirewallConditionsComplete,
  createEmptyConditionDraft,
  draftsFromParsedConditions,
  fitsConditionsBuilder,
  parseFirewallConditions,
  serializeFirewallConditions,
  type FirewallConditionDraft,
} from '@/lib/firewall/conditions'
import type { FirewallRule } from '@/lib/firewall/types'
import {
  useCreateConsoleWafRule,
  useUpdateConsoleWafRule,
  type UpdateConsoleWafRuleParams,
} from '@/lib/react-query/hooks/manager'
import { getErrorMessage } from '@/lib/utils/error-formatting'

const DEFAULT_PRIORITY = 100

export type RuleFormValues = {
  name: string
  description: string
  priority: number
  enabled: boolean
  /** Null when the stored conditions do not fit the builder and stay as they are. */
  conditions: FirewallConditionDraft[] | null
  config: object | undefined
}

/** `config` from the JSON field: empty means none; anything but an object is an error. */
export function parseRuleConfig(
  text: string,
): { config: object | undefined } | { error: string } {
  if (!text.trim()) return { config: undefined }
  try {
    const parsed = JSON.parse(text) as unknown
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
      return { config: parsed }
    }
  } catch {
    // Reported below.
  }
  return { error: 'Config must be a JSON object.' }
}

/** Only the fields the form changed, so the update leaves the rest as stored. */
export function ruleChanges(
  rule: FirewallRule,
  values: RuleFormValues,
): Omit<UpdateConsoleWafRuleParams, 'ruleId'> {
  const changes: Omit<UpdateConsoleWafRuleParams, 'ruleId'> = {}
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
  if (
    JSON.stringify(values.config ?? {}) !== JSON.stringify(rule.config ?? {})
  ) {
    changes.config = values.config ?? {}
  }
  return changes
}

function configText(config: object | undefined): string {
  if (!config || Object.keys(config).length === 0) return ''
  return JSON.stringify(config, null, 2)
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
  const [name, setName] = useState('')
  const [description, setDescription] = useState('')
  const [action, setAction] = useState<FirewallCreatableAction>(
    WafRuleAction.Deny,
  )
  const [priority, setPriority] = useState(DEFAULT_PRIORITY)
  const [enabled, setEnabled] = useState(true)
  const [conditions, setConditions] = useState<FirewallConditionDraft[]>([
    createEmptyConditionDraft(),
  ])
  const [config, setConfig] = useState('')

  const conditionsFit = !rule || fitsConditionsBuilder(rule.conditions)

  useEffect(() => {
    if (!open) return
    setRuleId(undefined)
    setName(rule?.name ?? '')
    setDescription(rule?.description ?? '')
    setAction(
      (rule?.action as FirewallCreatableAction | undefined) ??
        WafRuleAction.Deny,
    )
    setPriority(rule?.priority ?? DEFAULT_PRIORITY)
    setEnabled(rule?.enabled ?? true)
    setConditions(
      rule
        ? draftsFromParsedConditions(parseFirewallConditions(rule.conditions))
        : [createEmptyConditionDraft()],
    )
    setConfig(configText(rule?.config))
  }, [open, rule])

  const parsedConfig = parseRuleConfig(config)
  const configError = 'error' in parsedConfig ? parsedConfig.error : null
  const values: RuleFormValues = {
    name,
    description,
    priority,
    enabled,
    conditions: conditionsFit ? conditions : null,
    config: 'config' in parsedConfig ? parsedConfig.config : undefined,
  }
  const changes = rule ? ruleChanges(rule, values) : null
  const canSubmit =
    name.trim().length > 0 &&
    !configError &&
    (!conditionsFit || areFirewallConditionsComplete(conditions, 'api')) &&
    (!changes || Object.keys(changes).length > 0)

  const handleSubmit = async () => {
    if (!canSubmit) return
    try {
      if (rule) {
        await updateMutation.mutateAsync({ ruleId: rule.$id, ...changes })
        toast.success('Console WAF rule updated')
      } else {
        await createMutation.mutateAsync({
          ruleId: ruleId ?? ID.unique(),
          name: name.trim(),
          description: description.trim() || undefined,
          action,
          priority,
          enabled,
          conditions: serializeFirewallConditions(conditions),
          config: values.config,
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
                  value={name}
                  onChange={(e) => setName(e.target.value)}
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
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Optional description of what this rule does"
                  rows={2}
                  disabled={isPending}
                />
              </div>

              {conditionsFit ? (
                <ConditionsBuilder
                  conditions={conditions}
                  onChange={setConditions}
                  resourceType="api"
                  action={action}
                  onActionChange={rule ? undefined : setAction}
                  actionReadOnly={!!rule}
                  premiumGeoEnabled
                  disabled={isPending}
                />
              ) : (
                <StoredConditions rule={rule!} />
              )}

              <div className="space-y-2">
                <Label htmlFor="console-waf-rule-config">Config</Label>
                <Textarea
                  id="console-waf-rule-config"
                  value={config}
                  onChange={(e) => setConfig(e.target.value)}
                  placeholder='Optional JSON for the action, e.g. {"limit": 10, "interval": 60}'
                  rows={4}
                  className="font-mono text-[12px]"
                  disabled={isPending}
                  aria-invalid={!!configError}
                />
                {configError ? (
                  <p className="text-[12px] text-destructive">{configError}</p>
                ) : null}
              </div>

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
                  value={priority}
                  onValueChange={setPriority}
                  disabled={isPending}
                />
              </div>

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
                  checked={enabled}
                  onCheckedChange={setEnabled}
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
function StoredConditions({ rule }: { rule: FirewallRule }) {
  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card">
      <div className="flex items-start justify-between gap-3 border-b border-border px-5 py-3.5">
        <div>
          <h3 className="text-[14px] font-semibold text-foreground">
            Conditions
          </h3>
          <p className="mt-1 text-[12px] text-muted-foreground">
            These conditions use groups or several values per condition, which
            the editor cannot show. Saving keeps them unchanged.
          </p>
        </div>
        <RuleActionBadge action={rule.action} />
      </div>
      <pre className="max-h-72 overflow-auto px-5 py-4 font-mono text-[12px] text-foreground">
        {JSON.stringify(rule.conditions, null, 2)}
      </pre>
    </div>
  )
}
