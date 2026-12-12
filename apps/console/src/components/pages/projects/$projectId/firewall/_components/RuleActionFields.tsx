import { WafRuleAction } from '@appwrite.io/console'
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
import {
  CHALLENGE_DIFFICULTY_MAX,
  CHALLENGE_DIFFICULTY_MIN,
  CHALLENGE_TTL_MAX,
  CHALLENGE_TTL_MIN,
  FIREWALL_CHALLENGE_TYPES,
  FIREWALL_RATE_LIMIT_KEYS,
  FIREWALL_RATE_LIMIT_STRATEGIES,
  MAX_BUCKET_SIZE_MAX,
  MAX_BUCKET_SIZE_MIN,
  type FirewallActionFields,
  type FirewallChallengeType,
  type FirewallRateLimitKey,
  type FirewallRateLimitStrategy,
} from '@/lib/firewall/actions'
import { useT } from '@/lib/i18n/translate'
import { PasswordChallengeFields } from './PasswordChallengeFields'

interface RuleActionFieldsProps {
  action: string
  value: FirewallActionFields
  onChange: (next: FirewallActionFields) => void
  /** Prefix for the input ids, unique on the page. */
  idPrefix: string
  disabled?: boolean
  /** The rate-limit strategy is fixed once a rule exists. */
  strategyReadOnly?: boolean
  /** Password challenges apply to sites and functions only. */
  passwordUnavailable: boolean
  /** The rule already has a password, kept when the field is left empty. */
  hasStoredPassword: boolean
}

/** The fields under a rule's action: rate limit, challenge or redirect. */
export function RuleActionFields({
  action,
  value,
  onChange,
  idPrefix,
  disabled,
  strategyReadOnly,
  passwordUnavailable,
  hasStoredPassword,
}: RuleActionFieldsProps) {
  const t = useT()
  const set = (patch: Partial<FirewallActionFields>) =>
    onChange({ ...value, ...patch })

  if (action === WafRuleAction.RateLimit) {
    return (
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label
            htmlFor={strategyReadOnly ? undefined : `${idPrefix}-strategy`}
            className="text-[12px]"
          >
            {t('Strategy')}
          </Label>
          {strategyReadOnly ? (
            <div className="flex h-9 w-full items-center rounded-md border border-input bg-muted/40 px-3 text-[13px] text-muted-foreground">
              {t(
                FIREWALL_RATE_LIMIT_STRATEGIES.find(
                  (s) => s.value === value.strategy,
                )?.label ?? value.strategy,
              )}
            </div>
          ) : (
            <Select
              value={value.strategy}
              disabled={disabled}
              onValueChange={(strategy) =>
                set({ strategy: strategy as FirewallRateLimitStrategy })
              }
            >
              <SelectTrigger id={`${idPrefix}-strategy`} className="h-9 w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {FIREWALL_RATE_LIMIT_STRATEGIES.map((s) => (
                  <SelectItem key={s.value} value={s.value}>
                    {t(s.label)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
        </div>
        <div className="space-y-1.5">
          <Label htmlFor={`${idPrefix}-key`} className="text-[12px]">
            {t('Limit by')}
          </Label>
          <Select
            value={value.key}
            disabled={disabled}
            onValueChange={(key) => set({ key: key as FirewallRateLimitKey })}
          >
            <SelectTrigger id={`${idPrefix}-key`} className="h-9 w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {FIREWALL_RATE_LIMIT_KEYS.map((k) => (
                <SelectItem key={k.value} value={k.value}>
                  {t(k.label)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="space-y-1.5">
          <Label htmlFor={`${idPrefix}-limit`} className="text-[12px]">
            {t('Request limit')}
          </Label>
          <NumberInput
            id={`${idPrefix}-limit`}
            min={1}
            value={value.limit}
            onValueChange={(limit) => set({ limit })}
            disabled={disabled}
          />
        </div>
        <div className="space-y-1.5">
          <Label htmlFor={`${idPrefix}-interval`} className="text-[12px]">
            {t('Interval (seconds)')}
          </Label>
          <NumberInput
            id={`${idPrefix}-interval`}
            min={1}
            value={value.interval}
            onValueChange={(interval) => set({ interval })}
            disabled={disabled}
          />
        </div>
        {value.strategy === 'tokenBucket' ? (
          <div className="space-y-1.5 sm:col-span-2">
            <Label
              htmlFor={`${idPrefix}-max-bucket-size`}
              className="text-[12px]"
            >
              {t('Max bucket size')}
            </Label>
            <NumberInput
              id={`${idPrefix}-max-bucket-size`}
              min={MAX_BUCKET_SIZE_MIN}
              max={MAX_BUCKET_SIZE_MAX}
              value={value.maxBucketSize}
              onValueChange={(maxBucketSize) => set({ maxBucketSize })}
              disabled={disabled}
            />
            <p className="text-[12px] text-muted-foreground">
              {t(
                'The largest burst allowed. Defaults to the request limit when left unset.',
              )}
            </p>
          </div>
        ) : null}
      </div>
    )
  }

  if (action === WafRuleAction.Challenge) {
    const isPassword = value.challengeType === 'password'
    return (
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1.5 sm:col-span-2">
          <Label htmlFor={`${idPrefix}-challenge-type`} className="text-[12px]">
            {t('Challenge type')}
          </Label>
          <Select
            value={value.challengeType}
            disabled={disabled}
            onValueChange={(challengeType) =>
              set({ challengeType: challengeType as FirewallChallengeType })
            }
          >
            <SelectTrigger
              id={`${idPrefix}-challenge-type`}
              className="h-9 w-full"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {FIREWALL_CHALLENGE_TYPES.map((type) => (
                <SelectItem
                  key={type.value}
                  value={type.value}
                  disabled={type.value === 'password' && passwordUnavailable}
                >
                  {t(type.label)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {passwordUnavailable || isPassword ? (
            <p className="text-[12px] text-muted-foreground">
              {t('Password challenges apply to sites and functions only.')}
            </p>
          ) : null}
        </div>
        {isPassword ? (
          <PasswordChallengeFields
            idPrefix={idPrefix}
            password={value.password}
            onPasswordChange={(password) => set({ password })}
            hasStoredPassword={hasStoredPassword}
            attempts={value.attempts}
            onAttemptsChange={(attempts) => set({ attempts })}
            attemptsInterval={value.attemptsInterval}
            onAttemptsIntervalChange={(attemptsInterval) =>
              set({ attemptsInterval })
            }
            disabled={disabled}
          />
        ) : (
          <div className="space-y-1.5">
            <Label htmlFor={`${idPrefix}-difficulty`} className="text-[12px]">
              {t('Difficulty')}
            </Label>
            <NumberInput
              id={`${idPrefix}-difficulty`}
              min={CHALLENGE_DIFFICULTY_MIN}
              max={CHALLENGE_DIFFICULTY_MAX}
              value={value.difficulty}
              onValueChange={(difficulty) => set({ difficulty })}
              disabled={disabled}
            />
            <p className="text-[12px] text-muted-foreground">
              {t('1 (easiest) to 5 (hardest).')}
            </p>
          </div>
        )}
        <div className="space-y-1.5">
          <Label htmlFor={`${idPrefix}-ttl`} className="text-[12px]">
            {t('TTL (seconds)')}
          </Label>
          <NumberInput
            id={`${idPrefix}-ttl`}
            min={CHALLENGE_TTL_MIN}
            max={CHALLENGE_TTL_MAX}
            value={value.ttl}
            onValueChange={(ttl) => set({ ttl })}
            disabled={disabled}
          />
          <p className="text-[12px] text-muted-foreground">
            {t('How long a visitor stays cleared after passing.')}
          </p>
        </div>
      </div>
    )
  }

  if (action === WafRuleAction.Redirect) {
    return (
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label htmlFor={`${idPrefix}-location`} className="text-[12px]">
            {t('Redirect location')}
          </Label>
          <Input
            id={`${idPrefix}-location`}
            value={value.location}
            onChange={(e) => set({ location: e.target.value })}
            placeholder="https://example.com"
            disabled={disabled}
          />
        </div>
        <div className="space-y-1.5">
          <Label htmlFor={`${idPrefix}-status-code`} className="text-[12px]">
            {t('Status code')}
          </Label>
          <NumberInput
            id={`${idPrefix}-status-code`}
            min={300}
            max={399}
            value={value.statusCode}
            onValueChange={(statusCode) => set({ statusCode })}
            disabled={disabled}
          />
        </div>
      </div>
    )
  }

  return null
}
