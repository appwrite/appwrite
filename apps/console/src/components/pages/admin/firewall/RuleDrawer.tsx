import { useEffect, useState, type ReactNode } from 'react'
import { useMutation } from '@tanstack/react-query'
import { WafRuleAction } from '@appwrite.io/console'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { IdInput } from '@/components/ui/id-input'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NumberInput } from '@/components/ui/number-input'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { ConditionsBuilder } from '@/components/pages/projects/$projectId/firewall/_components/ConditionsBuilder'
import { PriorityHint } from '@/components/pages/projects/$projectId/firewall/_components/PriorityHint'
import { adminPreview } from '@/lib/appwrite/admin-preview'
import {
  CHALLENGE_ATTEMPTS_DEFAULT,
  CHALLENGE_ATTEMPTS_INTERVAL_DEFAULT,
  CHALLENGE_DIFFICULTY_DEFAULT,
  CHALLENGE_DIFFICULTY_MAX,
  CHALLENGE_DIFFICULTY_MIN,
  CHALLENGE_TTL_DEFAULT,
  CHALLENGE_TTL_MAX,
  CHALLENGE_TTL_MIN,
  FIREWALL_RATE_LIMIT_KEYS,
  FIREWALL_RATE_LIMIT_KEY_DEFAULT,
  FIREWALL_RATE_LIMIT_STRATEGIES,
  FIREWALL_RATE_LIMIT_STRATEGY_DEFAULT,
  MAX_BUCKET_SIZE_MAX,
  MAX_BUCKET_SIZE_MIN,
  getRuleChallenge,
  getRuleRateLimit,
  getRuleRedirect,
  type FirewallCreatableAction,
  type FirewallRateLimitKey,
  type FirewallRateLimitStrategy,
} from '@/lib/firewall/actions'
import {
  areFirewallConditionsComplete,
  createEmptyConditionDraft,
  draftsFromParsedConditions,
  fitsConditionsBuilder,
  formatConditionSummary,
  parseFirewallConditions,
  serializeFirewallConditions,
  type FirewallConditionDraft,
} from '@/lib/firewall/conditions'
import type { FirewallRule } from '@/lib/firewall/types'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import {
  createFirewallRule,
  updateFirewallRule,
} from '@/lib/react-query/hooks/waf'
import { toastActionError } from '../actions/ActionDialog'

/** Console rules guard the Console's API: they have no site or function. */
const RESOURCE_TYPE = 'api'

const DEFAULT_FORM = {
  name: '',
  description: '',
  action: WafRuleAction.Deny as FirewallCreatableAction,
  priority: 100,
  enabled: true,
  limit: 100,
  interval: 60,
  key: FIREWALL_RATE_LIMIT_KEY_DEFAULT as FirewallRateLimitKey,
  strategy: FIREWALL_RATE_LIMIT_STRATEGY_DEFAULT as FirewallRateLimitStrategy,
  maxBucketSize: 50,
  /** New rules are compute challenges; a stored password challenge keeps its type. */
  challengeType: 'compute',
  difficulty: CHALLENGE_DIFFICULTY_DEFAULT,
  ttl: CHALLENGE_TTL_DEFAULT,
  attempts: CHALLENGE_ATTEMPTS_DEFAULT,
  attemptsInterval: CHALLENGE_ATTEMPTS_INTERVAL_DEFAULT,
  location: '/',
  statusCode: 302,
}

type Form = typeof DEFAULT_FORM

function formFromRule(rule: FirewallRule): Form {
  const rateLimit = getRuleRateLimit(rule)
  const challenge = getRuleChallenge(rule)
  const redirect = getRuleRedirect(rule)
  return {
    name: rule.name,
    description: rule.description || '',
    action: String(rule.action) as FirewallCreatableAction,
    priority: rule.priority,
    enabled: rule.enabled,
    limit: rateLimit?.limit ?? DEFAULT_FORM.limit,
    interval: rateLimit?.interval ?? DEFAULT_FORM.interval,
    key: rateLimit?.key ?? DEFAULT_FORM.key,
    strategy: rateLimit?.strategy ?? DEFAULT_FORM.strategy,
    // 0 on rules that are not token buckets.
    maxBucketSize:
      rateLimit?.maxBucketSize && rateLimit.maxBucketSize > 0
        ? rateLimit.maxBucketSize
        : (rateLimit?.limit ?? DEFAULT_FORM.maxBucketSize),
    challengeType: challenge?.challengeType || DEFAULT_FORM.challengeType,
    difficulty: challenge?.difficulty ?? DEFAULT_FORM.difficulty,
    ttl: challenge?.ttl ?? DEFAULT_FORM.ttl,
    attempts: challenge?.attempts ?? DEFAULT_FORM.attempts,
    attemptsInterval:
      challenge?.attemptsInterval ?? DEFAULT_FORM.attemptsInterval,
    location: redirect?.location ?? DEFAULT_FORM.location,
    statusCode: redirect?.statusCode ?? DEFAULT_FORM.statusCode,
  }
}

/**
 * Create a Console WAF rule, or update `rule`. Conditions the builder cannot
 * hold (`or` groups, several values in one condition) are shown as stored
 * and left out of the update, so saving never rewrites them.
 */
export function RuleDrawer({
  open,
  onOpenChange,
  rule,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** The rule to update; null creates one. */
  rule: FirewallRule | null
}) {
  const refresh = useAdminRefresh()
  const [ruleId, setRuleId] = useState<string | undefined>()
  const [form, setForm] = useState<Form>(DEFAULT_FORM)
  const [conditions, setConditions] = useState<FirewallConditionDraft[]>([
    createEmptyConditionDraft(),
  ])
  const editable = !rule || fitsConditionsBuilder(rule.conditions)
  const stored = rule ? parseFirewallConditions(rule.conditions) : []

  useEffect(() => {
    if (!open) return
    setRuleId(undefined)
    setForm(rule ? formFromRule(rule) : DEFAULT_FORM)
    setConditions(
      rule
        ? draftsFromParsedConditions(parseFirewallConditions(rule.conditions))
        : [createEmptyConditionDraft()],
    )
  }, [open, rule])

  const set = (patch: Partial<Form>) =>
    setForm((current) => ({ ...current, ...patch }))

  const save = useMutation({
    mutationFn: () => {
      const waf = adminPreview.waf()
      const fields = {
        name: form.name.trim(),
        description: form.description.trim(),
        priority: form.priority,
        enabled: form.enabled,
        conditions: editable
          ? serializeFirewallConditions(conditions)
          : undefined,
        limit: form.limit,
        interval: form.interval,
        key: form.key,
        strategy: form.strategy,
        maxBucketSize: form.maxBucketSize,
        challengeType: form.challengeType,
        difficulty: form.difficulty,
        ttl: form.ttl,
        // Password challenges keep their stored password: none is sent.
        attempts: form.attempts,
        attemptsInterval: form.attemptsInterval,
        location: form.location.trim(),
        statusCode: form.statusCode,
      }
      return rule
        ? updateFirewallRule(waf, {
            ...fields,
            ruleId: rule.$id,
            action: rule.action,
          })
        : createFirewallRule(waf, {
            ...fields,
            ruleId,
            action: form.action,
            resourceType: RESOURCE_TYPE,
          })
    },
    onSuccess: async () => {
      toast.success(rule ? 'Rule updated' : 'Rule created')
      await refresh()
      onOpenChange(false)
    },
    onError: toastActionError,
  })

  const action = rule
    ? (String(rule.action) as FirewallCreatableAction)
    : form.action
  const canSubmit =
    form.name.trim().length > 0 &&
    (!editable || areFirewallConditionsComplete(conditions, RESOURCE_TYPE)) &&
    (action !== WafRuleAction.RateLimit ||
      (form.limit > 0 &&
        form.interval > 0 &&
        (form.strategy !== 'tokenBucket' ||
          (form.maxBucketSize >= MAX_BUCKET_SIZE_MIN &&
            form.maxBucketSize <= MAX_BUCKET_SIZE_MAX)))) &&
    (action !== WafRuleAction.Challenge ||
      ((form.challengeType === 'password' ||
        (form.difficulty >= CHALLENGE_DIFFICULTY_MIN &&
          form.difficulty <= CHALLENGE_DIFFICULTY_MAX)) &&
        form.ttl >= CHALLENGE_TTL_MIN &&
        form.ttl <= CHALLENGE_TTL_MAX)) &&
    (action !== WafRuleAction.Redirect ||
      (form.location.trim().length > 0 && form.statusCode > 0))
  const pending = save.isPending

  const extras =
    action === WafRuleAction.RateLimit ? (
      <div className="grid gap-3 sm:grid-cols-2">
        <Field label="Strategy" id="admin-waf-strategy">
          <Select
            value={form.strategy}
            disabled={pending || !!rule}
            onValueChange={(value) =>
              set({ strategy: value as FirewallRateLimitStrategy })
            }
          >
            <SelectTrigger id="admin-waf-strategy" className="h-9 w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {FIREWALL_RATE_LIMIT_STRATEGIES.map((s) => (
                <SelectItem key={s.value} value={s.value}>
                  {s.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field label="Limit by" id="admin-waf-key">
          <Select
            value={form.key}
            disabled={pending}
            onValueChange={(value) =>
              set({ key: value as FirewallRateLimitKey })
            }
          >
            <SelectTrigger id="admin-waf-key" className="h-9 w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {FIREWALL_RATE_LIMIT_KEYS.map((k) => (
                <SelectItem key={k.value} value={k.value}>
                  {k.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field label="Request limit" id="admin-waf-limit">
          <NumberInput
            id="admin-waf-limit"
            min={1}
            value={form.limit}
            disabled={pending}
            onValueChange={(limit) => set({ limit })}
          />
        </Field>
        <Field label="Interval (seconds)" id="admin-waf-interval">
          <NumberInput
            id="admin-waf-interval"
            min={1}
            value={form.interval}
            disabled={pending}
            onValueChange={(interval) => set({ interval })}
          />
        </Field>
        {form.strategy === 'tokenBucket' ? (
          <Field
            label="Max bucket size"
            id="admin-waf-bucket"
            className="sm:col-span-2"
          >
            <NumberInput
              id="admin-waf-bucket"
              min={MAX_BUCKET_SIZE_MIN}
              max={MAX_BUCKET_SIZE_MAX}
              value={form.maxBucketSize}
              disabled={pending}
              onValueChange={(maxBucketSize) => set({ maxBucketSize })}
            />
          </Field>
        ) : null}
        {rule ? (
          <p className="text-[12px] text-muted-foreground sm:col-span-2">
            The strategy is set when the rule is created.
          </p>
        ) : null}
      </div>
    ) : action === WafRuleAction.Challenge ? (
      <div className="grid gap-3 sm:grid-cols-2">
        {form.challengeType === 'password' ? null : (
          <Field
            label="Difficulty"
            id="admin-waf-difficulty"
            hint="1 (easiest) to 5 (hardest)."
          >
            <NumberInput
              id="admin-waf-difficulty"
              min={CHALLENGE_DIFFICULTY_MIN}
              max={CHALLENGE_DIFFICULTY_MAX}
              value={form.difficulty}
              disabled={pending}
              onValueChange={(difficulty) => set({ difficulty })}
            />
          </Field>
        )}
        <Field
          label="TTL (seconds)"
          id="admin-waf-ttl"
          hint="How long a visitor stays cleared after passing."
        >
          <NumberInput
            id="admin-waf-ttl"
            min={CHALLENGE_TTL_MIN}
            max={CHALLENGE_TTL_MAX}
            value={form.ttl}
            disabled={pending}
            onValueChange={(ttl) => set({ ttl })}
          />
        </Field>
      </div>
    ) : action === WafRuleAction.Redirect ? (
      <div className="grid gap-3 sm:grid-cols-2">
        <Field label="Redirect location" id="admin-waf-location">
          <Input
            id="admin-waf-location"
            value={form.location}
            disabled={pending}
            onChange={(e) => set({ location: e.target.value })}
            placeholder="https://appwrite.io"
          />
        </Field>
        <Field label="Status code" id="admin-waf-status">
          <NumberInput
            id="admin-waf-status"
            min={300}
            max={399}
            value={form.statusCode}
            disabled={pending}
            onValueChange={(statusCode) => set({ statusCode })}
          />
        </Field>
      </div>
    ) : null

  return (
    <BaseDrawer
      open={open}
      onOpenChange={(next) => !pending && onOpenChange(next)}
      title={rule ? 'Update Console rule' : 'Create Console rule'}
      description="Applies to every request to the Console's API, in every region."
      maxWidth="sm:max-w-xl"
    >
      <div className="shrink-0 border-t border-border" />
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="min-h-0 flex-1 space-y-5 overflow-y-auto px-6 py-6">
          <Field label="Name" id="admin-waf-name">
            <Input
              id="admin-waf-name"
              value={form.name}
              disabled={pending}
              maxLength={128}
              onChange={(e) => set({ name: e.target.value })}
              placeholder="e.g. Deny proxy networks"
            />
          </Field>
          <Field label="Description" id="admin-waf-description">
            <Textarea
              id="admin-waf-description"
              value={form.description}
              disabled={pending}
              maxLength={1024}
              rows={2}
              onChange={(e) => set({ description: e.target.value })}
              placeholder="Why the rule exists, and when to remove it"
            />
          </Field>

          {editable ? (
            <ConditionsBuilder
              conditions={conditions}
              onChange={setConditions}
              resourceType={RESOURCE_TYPE}
              action={action}
              onActionChange={
                rule ? undefined : (next) => set({ action: next })
              }
              actionReadOnly={!!rule}
              actionExtras={extras}
              disabled={pending}
              premiumGeoEnabled
            />
          ) : (
            <div className="space-y-3">
              <div className="space-y-2 rounded-lg border border-border px-4 py-3">
                <p className="text-[13px] font-medium text-foreground">
                  Conditions
                </p>
                <ul className="space-y-1 font-mono text-[12px] text-foreground/90">
                  {stored.map((condition, index) => (
                    <li key={index} className="break-all">
                      {formatConditionSummary(condition)}
                    </li>
                  ))}
                </ul>
                <p className="text-[12px] text-muted-foreground">
                  These conditions use groups or several values, which the
                  builder can't show. Saving keeps them as they are.
                </p>
              </div>
              {extras}
            </div>
          )}

          <Field
            label={
              <span className="inline-flex items-center gap-1.5">
                Priority
                <PriorityHint />
              </span>
            }
            id="admin-waf-priority"
          >
            <NumberInput
              id="admin-waf-priority"
              min={-100000}
              max={100000}
              value={form.priority}
              disabled={pending}
              onValueChange={(priority) => set({ priority })}
            />
          </Field>

          {rule ? null : (
            <div className="space-y-2">
              <Label>Rule ID</Label>
              <IdInput value={ruleId} onChange={setRuleId} />
            </div>
          )}

          <div className="flex items-center justify-between rounded-lg border border-border px-4 py-3">
            <div>
              <p className="text-[13px] font-medium text-foreground">Enabled</p>
              <p className="mt-0.5 text-[12px] text-muted-foreground">
                Every region enforces the change on its next request.
              </p>
            </div>
            <Switch
              checked={form.enabled}
              disabled={pending}
              onCheckedChange={(enabled) => set({ enabled })}
              aria-label="Enabled"
            />
          </div>
        </div>

        <div className="flex shrink-0 items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
          <Button
            onClick={() => save.mutate()}
            disabled={!canSubmit || pending}
          >
            {rule ? 'Update' : 'Create rule'}
          </Button>
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={pending}
          >
            Cancel
          </Button>
        </div>
      </div>
    </BaseDrawer>
  )
}

function Field({
  label,
  id,
  hint,
  className,
  children,
}: {
  label: ReactNode
  id: string
  hint?: string
  className?: string
  children: ReactNode
}) {
  return (
    <div className={className ? `space-y-1.5 ${className}` : 'space-y-1.5'}>
      <Label htmlFor={id} className="text-[12px]">
        {label}
      </Label>
      {children}
      {hint ? (
        <p className="text-[12px] text-muted-foreground">{hint}</p>
      ) : null}
    </div>
  )
}
