import { useMemo, useState } from 'react'
import { useParams } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { NumberInput } from '@/components/ui/number-input'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { SearchableSelect } from '@/components/global/shared/SearchableSelect'
import { Plus, Trash2, X } from 'lucide-react'
import {
  FIREWALL_HTTP_METHODS,
  acceptsMultipleValues,
  createEmptyConditionDraft,
  defaultOperatorForAttribute,
  getOperatorsForAttribute,
  isDynamicKeyAttribute,
  isNoValueOperator,
  isOperatorAllowedForAttribute,
  isAttributeAvailable,
  isSecondsAttribute,
  isTextMatchOperator,
  type FirewallConditionAttribute,
  type FirewallConditionDraft,
  type FirewallConditionOperator,
  type FirewallResourceType,
} from '@/lib/firewall/conditions'
import {
  FIREWALL_CREATABLE_ACTIONS,
  getFirewallActionDotClass,
  getFirewallActionLabel,
  type FirewallCreatableAction,
} from '@/lib/firewall/actions'
import {
  useContinents,
  useCountries,
  useProjectAddons,
} from '@/lib/react-query/hooks'
import {
  ADDON_KEY_PREMIUM_GEO_DB,
  findActiveOrPendingAddon,
} from '@/lib/billing/addons'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import {
  createTimeUnitPair,
  fromSeconds,
  toSeconds,
  type TimeUnit,
} from '@/lib/utils/time-unit-converter'
import type { ReactNode } from 'react'
import { ConditionAttributeSelect } from './ConditionAttributeSelect'

/** Examples only. Never use bare `/` - it looks like a real value when the field is empty. */
const PATH_PLACEHOLDERS: Record<FirewallResourceType, string> = {
  api: 'e.g. /v1/account',
  functions: 'e.g. /api',
  sites: 'e.g. /about',
}

/**
 * Example value hints for attributes rendered by the generic text input (the
 * `default` case below). Attributes with a dedicated input branch set their own
 * placeholder; anything absent here falls back to a plain "Value".
 */
const ATTRIBUTE_VALUE_PLACEHOLDERS: Partial<
  Record<FirewallConditionAttribute, string>
> = {
  protocol: 'e.g. https',
  queryKeys: 'e.g. redirect',
  accept: 'e.g. application/json',
  acceptLanguage: 'e.g. en-US',
  cookie: 'e.g. a_session_console',
  postalCode: 'e.g. 94107',
  latitude: 'e.g. 37.7749',
  longitude: 'e.g. -122.4194',
  timeZone: 'e.g. America/Los_Angeles',
  weatherCode: 'e.g. USCA0746',
  isp: 'e.g. Comcast Cable',
  autonomousSystemNumber: 'e.g. 15169',
  autonomousSystemOrganization: 'e.g. Google LLC',
  connectionType: 'e.g. Cellular',
  connectionUsageType: 'e.g. residential',
  connectionOrganization: 'e.g. Google LLC',
}

interface ConditionsBuilderProps {
  conditions: FirewallConditionDraft[]
  onChange: (
    next:
      | FirewallConditionDraft[]
      | ((prev: FirewallConditionDraft[]) => FirewallConditionDraft[]),
  ) => void
  disabled?: boolean
  resourceType?: FirewallResourceType
  /** When set, renders the Vercel-style Then action row. */
  action?: FirewallCreatableAction
  onActionChange?: (action: FirewallCreatableAction) => void
  /** When true, shows the Then action but does not allow changing it. */
  actionReadOnly?: boolean
  /** Extra fields under the Then action (rate limit / redirect). */
  actionExtras?: ReactNode
  /**
   * Whether premium geo attributes can be picked. Leave unset to read it from
   * the current project's Premium Geo DB addon.
   */
  premiumGeoEnabled?: boolean
  className?: string
}

function RailLabel({ children }: { children: ReactNode }) {
  return (
    <span className="relative z-10 bg-card px-1.5 text-[13px] font-semibold leading-none text-foreground">
      {children}
    </span>
  )
}

const DURATION_UNITS: TimeUnit[] = ['seconds', 'minutes', 'hours', 'days']

const DURATION_UNIT_LABELS: Record<string, string> = {
  seconds: 'Seconds',
  minutes: 'Minutes',
  hours: 'Hours',
  days: 'Days',
}

/** Prefilled when switching to session / MFA age: shows as 5 minutes. */
const DEFAULT_DURATION_SECONDS = '300'

/**
 * Duration input for session / MFA age. The draft value stays in seconds; the
 * unit starts at the one with the smallest whole value (300 → 5 minutes).
 */
function ConditionDurationInput({
  value,
  disabled,
  onChange,
}: {
  value: string
  disabled?: boolean
  onChange: (value: string) => void
}) {
  const t = useT()
  const seconds = Number(value) || 0
  const [unit, setUnit] = useState<TimeUnit>(
    () => createTimeUnitPair(seconds, { units: DURATION_UNITS }).unit,
  )
  // Six decimals keep one-second resolution in every unit (a day's error
  // stays under 0.05s), so the shown value always maps back to the stored one.
  const amount = Number(fromSeconds(seconds, unit).toFixed(6))

  return (
    <div className="flex w-full gap-2">
      <NumberInput
        value={amount}
        min={0}
        disabled={disabled}
        className="h-9 min-w-0 flex-1 font-mono text-[13px] tabular-nums"
        onValueChange={(next) =>
          onChange(String(Math.round(toSeconds(next, unit))))
        }
      />
      <Select
        value={unit}
        disabled={disabled}
        onValueChange={(next) => setUnit(next as TimeUnit)}
      >
        <SelectTrigger className="h-9 w-[9.5rem] shrink-0 text-[13px]">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {DURATION_UNITS.map((option) => (
            <SelectItem key={option} value={option}>
              {t(DURATION_UNIT_LABELS[option])}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  )
}

/**
 * Key input for headers / query conditions. The API prefix (`headers.` /
 * `query.`) is added automatically on submit.
 */
function ConditionKeyInput({
  attribute,
  value,
  disabled,
  onChange,
}: {
  attribute: 'headers' | 'query'
  value: string
  disabled?: boolean
  onChange: (value: string) => void
}) {
  const t = useT()
  return (
    <Input
      value={value}
      disabled={disabled}
      placeholder={
        attribute === 'headers'
          ? t('Key, e.g. x-custom-header')
          : t('Key, e.g. token')
      }
      className="h-9 w-full font-mono text-[13px]"
      onChange={(e) => onChange(e.target.value)}
    />
  )
}

function ConditionValueInput({
  attribute,
  operator,
  value,
  disabled,
  pathPlaceholder,
  onChange,
}: {
  attribute: FirewallConditionAttribute
  operator: FirewallConditionOperator
  value: string
  disabled?: boolean
  pathPlaceholder: string
  onChange: (value: string) => void
}) {
  const t = useT()
  const { data: countriesData, isLoading: countriesLoading } = useCountries()
  const { data: continentsData } = useContinents()

  const countryItems = useMemo(
    () =>
      (countriesData?.countries ?? []).map((country) => {
        const code = country.code.toUpperCase()
        return {
          value: code,
          label: country.name,
          description: code,
          inlineDescription: true,
          searchText: `${country.name} ${code} ${country.code}`,
        }
      }),
    [countriesData?.countries],
  )

  switch (attribute) {
    case 'method':
      return (
        <Select
          value={value || undefined}
          disabled={disabled}
          onValueChange={onChange}
        >
          <SelectTrigger className="h-9 w-full">
            <SelectValue placeholder={t('Select method')} />
          </SelectTrigger>
          <SelectContent>
            {FIREWALL_HTTP_METHODS.map((method) => (
              <SelectItem key={method} value={method}>
                {method}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )

    case 'country':
      // Text-match operators need a free-text value; a country picker can only
      // express an exact code, matching usage where country is a string column.
      if (isTextMatchOperator(operator)) {
        return (
          <Input
            value={value}
            disabled={disabled}
            placeholder={t('e.g. US')}
            className="h-9 w-full font-mono text-[13px]"
            onChange={(e) => onChange(e.target.value)}
          />
        )
      }
      return (
        <SearchableSelect
          value={value.toUpperCase()}
          onValueChange={onChange}
          items={countryItems}
          placeholder={t('Select a country')}
          searchPlaceholder={t('Search countries...')}
          emptyMessage={t('No country found.')}
          disabled={disabled}
          isFetching={countriesLoading}
          triggerClassName="h-9 w-full"
        />
      )

    case 'continent':
      // Text-match operators need a free-text value, same as country.
      if (isTextMatchOperator(operator)) {
        return (
          <Input
            value={value}
            disabled={disabled}
            placeholder={t('e.g. EU')}
            className="h-9 w-full font-mono text-[13px]"
            onChange={(e) => onChange(e.target.value)}
          />
        )
      }
      return (
        <Select
          value={value || undefined}
          disabled={disabled}
          onValueChange={onChange}
        >
          <SelectTrigger className="h-9 w-full">
            <SelectValue placeholder={t('Select a continent')} />
          </SelectTrigger>
          <SelectContent>
            {(continentsData?.continents ?? []).map((continent) => (
              <SelectItem
                key={continent.code}
                value={continent.code.toUpperCase()}
              >
                {continent.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )

    case 'path':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={pathPlaceholder}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'ip':
      // CIDR blocks only match on equal / not equal server-side.
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={
            isTextMatchOperator(operator)
              ? t('e.g. 203.0.113.10')
              : t('e.g. 203.0.113.10 or CIDR range 203.0.113.0/24')
          }
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'host':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={t('e.g. api.example.com')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'city':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={t('e.g. London')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'state':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={t('e.g. California')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'os':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={t('e.g. Windows')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'browser':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={t('e.g. Chrome')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'userAgent':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={t('e.g. curl/8.0')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    case 'sessionAge':
    case 'mfaAge':
      return (
        <ConditionDurationInput
          value={value}
          disabled={disabled}
          onChange={onChange}
        />
      )

    case 'headers':
    case 'query':
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={t('Value')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )

    default: {
      const hint = ATTRIBUTE_VALUE_PLACEHOLDERS[attribute]
      return (
        <Input
          value={value}
          disabled={disabled}
          placeholder={hint ?? t('Value')}
          className="h-9 w-full font-mono text-[13px]"
          onChange={(e) => onChange(e.target.value)}
        />
      )
    }
  }
}

/**
 * The value inputs of one condition. Operators the firewall checks against
 * every value get one input per value (kept one per line in the draft) and an
 * "Add value" button; every other operator edits a single value.
 */
function ConditionValues({
  attribute,
  operator,
  value,
  disabled,
  pathPlaceholder,
  onChange,
}: {
  attribute: FirewallConditionAttribute
  operator: FirewallConditionOperator
  value: string
  disabled?: boolean
  pathPlaceholder: string
  onChange: (value: string) => void
}) {
  const t = useT()
  const lines = value.split('\n')

  if (!acceptsMultipleValues(operator) || isSecondsAttribute(attribute)) {
    return (
      <ConditionValueInput
        attribute={attribute}
        operator={operator}
        value={lines[0] ?? ''}
        disabled={disabled}
        pathPlaceholder={pathPlaceholder}
        onChange={onChange}
      />
    )
  }

  const setLine = (index: number, next: string) =>
    onChange(lines.map((line, i) => (i === index ? next : line)).join('\n'))
  const removeLine = (index: number) =>
    onChange(lines.filter((_, i) => i !== index).join('\n'))
  const matchesNone = operator === 'notEqual' || operator === 'notContains'

  return (
    <div className="flex min-w-0 flex-col gap-2">
      {lines.map((line, index) => (
        <div key={index} className="flex min-w-0 items-center gap-2">
          <div className="min-w-0 flex-1">
            <ConditionValueInput
              attribute={attribute}
              operator={operator}
              value={line}
              disabled={disabled}
              pathPlaceholder={pathPlaceholder}
              onChange={(next) => setLine(index, next)}
            />
          </div>
          {lines.length > 1 ? (
            <Button
              type="button"
              variant="ghost"
              size="icon"
              className="h-9 w-9 shrink-0 text-muted-foreground hover:text-foreground"
              disabled={disabled}
              onClick={() => removeLine(index)}
              aria-label={t('Remove value')}
            >
              <X className="h-3.5 w-3.5" />
            </Button>
          ) : null}
        </div>
      ))}
      <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="h-7 gap-1 px-2 text-[12px] text-muted-foreground hover:text-foreground"
          disabled={disabled}
          onClick={() => onChange(`${value}\n`)}
        >
          <Plus className="h-3 w-3" />
          {t('Add value')}
        </Button>
        {lines.length > 1 ? (
          <span className="text-[12px] text-muted-foreground">
            {matchesNone
              ? t('Matches when none of these values match')
              : t('Matches any of these values')}
          </span>
        ) : null}
      </div>
    </div>
  )
}

export function ConditionsBuilder({
  conditions,
  onChange,
  disabled,
  resourceType = 'api',
  action,
  onActionChange,
  actionReadOnly = false,
  actionExtras,
  premiumGeoEnabled: premiumGeoEnabledOverride,
  className,
}: ConditionsBuilderProps) {
  const t = useT()
  const showThen = action != null && (onActionChange != null || actionReadOnly)
  const pathPlaceholder = PATH_PLACEHOLDERS[resourceType] ?? 'e.g. /v1/account'

  // Premium geo attributes (city / state) are only selectable when the project
  // has the Premium Geo DB addon active - the API rejects them otherwise.
  // Profiles without billing (self-hosted) have no addon gating.
  const { features } = useConsoleProfile()
  const params = useParams({ strict: false })
  const projectId = params.projectId as string | undefined
  const { addons } = useProjectAddons(
    features.billing && premiumGeoEnabledOverride === undefined
      ? (projectId ?? null)
      : null,
  )
  const premiumGeoEnabled =
    premiumGeoEnabledOverride ??
    (!features.billing ||
      findActiveOrPendingAddon(addons, ADDON_KEY_PREMIUM_GEO_DB)?.status ===
        'active')

  const updateAt = (index: number, patch: Partial<FirewallConditionDraft>) => {
    // Functional update so rapid typing never applies against a stale conditions array.
    onChange((prev) =>
      prev.map((condition, i) =>
        i === index ? { ...condition, ...patch } : condition,
      ),
    )
  }

  const setAttribute = (
    index: number,
    attribute: FirewallConditionAttribute,
  ) => {
    onChange((prev) =>
      prev.map((condition, i) => {
        if (i !== index) return condition
        const nextOperator = isOperatorAllowedForAttribute(
          attribute,
          condition.operator,
        )
          ? condition.operator
          : defaultOperatorForAttribute(attribute)
        return {
          ...condition,
          attribute,
          operator: nextOperator,
          // Clear value/key when switching attribute; method/country need discrete picks.
          value: isSecondsAttribute(attribute) ? DEFAULT_DURATION_SECONDS : '',
          key: '',
        }
      }),
    )
  }

  const removeAt = (index: number) => {
    onChange((prev) => {
      if (prev.length <= 1) {
        return [createEmptyConditionDraft()]
      }
      return prev.filter((_, i) => i !== index)
    })
  }

  const addCondition = () => {
    onChange((prev) => [...prev, createEmptyConditionDraft()])
  }

  return (
    <div
      className={cn(
        'overflow-hidden rounded-xl border border-border bg-card',
        className,
      )}
    >
      <div className="border-b border-border px-5 py-3.5">
        <h3 className="text-[14px] font-semibold text-foreground">
          {t('Configure')}
        </h3>
      </div>

      <div className="relative px-5 py-5">
        <div className="relative grid grid-cols-[3rem_minmax(0,1fr)] gap-x-3 gap-y-3">
          {/* Rail centered in the label column; labels/+ sit above it with opaque bg */}
          <div
            className="pointer-events-none absolute inset-y-0 start-0 w-12"
            aria-hidden
          >
            <div className="absolute inset-y-0 left-1/2 w-px -translate-x-1/2 bg-border" />
          </div>
          {conditions.map((condition, index) => {
            const operators = getOperatorsForAttribute(condition.attribute)
            return (
              <div key={condition.id} className="contents">
                <div className="relative z-10 flex items-center justify-center self-center">
                  <RailLabel>{index === 0 ? t('If') : t('And')}</RailLabel>
                </div>
                <div className="rounded-xl border border-border bg-background p-2.5">
                  <div className="flex items-start gap-2">
                    <div className="flex min-w-0 flex-1 flex-col gap-2">
                      <div className="flex min-w-0 items-center gap-2">
                        <ConditionAttributeSelect
                          value={condition.attribute}
                          resourceType={resourceType}
                          disabled={disabled}
                          premiumGeoEnabled={premiumGeoEnabled}
                          onValueChange={(attribute) =>
                            setAttribute(index, attribute)
                          }
                        />

                        <Select
                          value={condition.operator}
                          disabled={disabled}
                          onValueChange={(value) =>
                            updateAt(index, {
                              operator: value as FirewallConditionOperator,
                            })
                          }
                        >
                          <SelectTrigger className="h-9 w-[9.5rem] shrink-0">
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            {operators.map((op) => (
                              <SelectItem key={op.value} value={op.value}>
                                {t(op.label)}
                              </SelectItem>
                            ))}
                          </SelectContent>
                        </Select>
                      </div>

                      {isDynamicKeyAttribute(condition.attribute) ? (
                        // The key (e.g. a header name) gets its own row: beside a
                        // multi-value list it was squeezed and misaligned.
                        <div className="flex min-w-0 flex-col gap-2">
                          <ConditionKeyInput
                            attribute={condition.attribute}
                            value={condition.key ?? ''}
                            disabled={disabled}
                            onChange={(nextKey) =>
                              updateAt(index, { key: nextKey })
                            }
                          />
                          {isNoValueOperator(condition.operator) ? null : (
                            <div className="min-w-0">
                              <ConditionValues
                                attribute={condition.attribute}
                                operator={condition.operator}
                                value={condition.value}
                                disabled={disabled}
                                pathPlaceholder={pathPlaceholder}
                                onChange={(nextValue) =>
                                  updateAt(index, { value: nextValue })
                                }
                              />
                            </div>
                          )}
                        </div>
                      ) : isNoValueOperator(condition.operator) ? null : (
                        <ConditionValues
                          attribute={condition.attribute}
                          operator={condition.operator}
                          value={condition.value}
                          disabled={disabled}
                          pathPlaceholder={pathPlaceholder}
                          onChange={(nextValue) =>
                            updateAt(index, { value: nextValue })
                          }
                        />
                      )}

                      {!isAttributeAvailable(
                        condition.attribute,
                        resourceType,
                      ) ? (
                        <p className="text-[12px] text-destructive">
                          {t(
                            'Sites requests have no user session. Remove this condition or pick another.',
                          )}
                        </p>
                      ) : isSecondsAttribute(condition.attribute) ? (
                        <p className="text-[12px] text-muted-foreground">
                          {resourceType === 'api'
                            ? t(
                                'Empty for guests and API keys. Add an "Is empty" condition in a separate rule to block them too.',
                              )
                            : t(
                                'Read from the user JWT (x-appwrite-user-jwt) on the request. Empty when the request has none.',
                              )}
                        </p>
                      ) : null}
                    </div>

                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      className="h-9 w-9 shrink-0 self-center text-muted-foreground hover:text-foreground"
                      disabled={disabled}
                      onClick={() => removeAt(index)}
                      aria-label={t('Remove condition')}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </Button>
                  </div>
                </div>
              </div>
            )
          })}

          <div className="relative z-10 flex items-center justify-center self-center">
            {/* Opaque pad so the rail does not pass through the button */}
            <span className="bg-card p-1.5">
              <Button
                type="button"
                variant="outline"
                size="icon"
                className="h-7 w-7 rounded-md border-border bg-card text-muted-foreground hover:bg-card hover:text-foreground"
                disabled={disabled}
                onClick={addCondition}
                aria-label={t('Add condition')}
              >
                <Plus className="h-3.5 w-3.5" />
              </Button>
            </span>
          </div>
          <div aria-hidden />

          {showThen ? (
            <>
              <div className="relative z-10 flex justify-center self-start pt-2.5">
                <RailLabel>{t('Then')}</RailLabel>
              </div>
              <div className="space-y-3 rounded-xl border border-border bg-background p-2.5">
                {actionReadOnly ? (
                  <div className="flex h-9 w-full items-center gap-2 rounded-md border border-input bg-muted/40 px-3 text-[13px] text-muted-foreground sm:max-w-xs">
                    <span
                      className={cn(
                        'h-2 w-2 shrink-0 rounded-full',
                        getFirewallActionDotClass(String(action)),
                      )}
                    />
                    <span className="truncate">
                      {t(getFirewallActionLabel(String(action)))}
                    </span>
                  </div>
                ) : (
                  <Select
                    value={action}
                    disabled={disabled || !onActionChange}
                    onValueChange={(value) =>
                      onActionChange?.(value as FirewallCreatableAction)
                    }
                  >
                    <SelectTrigger className="h-9 w-full sm:max-w-xs">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {FIREWALL_CREATABLE_ACTIONS.map((item) => (
                        <SelectItem key={item} value={item}>
                          <span className="flex items-center gap-2">
                            <span
                              className={cn(
                                'h-2 w-2 shrink-0 rounded-full',
                                getFirewallActionDotClass(item),
                              )}
                            />
                            {t(getFirewallActionLabel(item))}
                          </span>
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                )}
                {actionExtras ? (
                  <div className="border-t border-border pt-3">
                    {actionExtras}
                  </div>
                ) : null}
              </div>
            </>
          ) : null}
        </div>
      </div>
    </div>
  )
}
