import type { ReactNode } from 'react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { formatJsonSample, type JsonSample } from '@/lib/ai/json-samples'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** A field of the create generation form: its label, control, error and hints. */
export function FormField({
  id,
  label,
  optional = false,
  hint,
  error,
  unsupported = false,
  className,
  children,
}: {
  /** ID of the control, for the label. */
  id?: string
  label: string
  /** Marks a field the API doesn't require, outside "Advanced". */
  optional?: boolean
  hint?: ReactNode
  error?: string | null
  /** The model is not known to accept this param. The field still works. */
  unsupported?: boolean
  className?: string
  children: ReactNode
}) {
  const t = useT()
  return (
    <div className={cn('min-w-0 space-y-2', className)}>
      {/* As tall as the badge, so fields side by side line up with or without it. */}
      <div className="flex min-h-[22px] flex-wrap items-center gap-2">
        <Label htmlFor={id} className="text-[13px]">
          {label}
        </Label>
        {optional ? (
          <Badge variant="secondary" className="text-[11px] font-normal">
            {t('Optional')}
          </Badge>
        ) : null}
      </div>
      {children}
      {error ? <p className="text-[12px] text-destructive">{error}</p> : null}
      {hint ? (
        <p className="text-[12px] text-muted-foreground">{hint}</p>
      ) : null}
      {unsupported ? (
        <p className="text-[12px] text-muted-foreground">
          {t('Not listed as supported by this model')}
        </p>
      ) : null}
    </div>
  )
}

/** One of the values the API whitelists, as the API names it. */
export function EnumSelect({
  id,
  value,
  onChange,
  options,
  disabled = false,
}: {
  id?: string
  value: string
  onChange: (value: string) => void
  /** Values as the API takes them. Shown as they are. */
  options: readonly string[]
  disabled?: boolean
}) {
  return (
    <Select value={value} onValueChange={onChange} disabled={disabled}>
      <SelectTrigger id={id} className="h-9 w-full text-[13px]">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map((option) => (
          <SelectItem key={option} value={option}>
            <span className="font-mono text-[12px]">{option}</span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/** A yes or no param: a checkbox with its label and what it does. */
export function CheckboxField({
  id,
  label,
  hint,
  checked,
  onCheckedChange,
  unsupported = false,
  disabled = false,
  className,
}: {
  id: string
  label: string
  hint?: string
  checked: boolean
  onCheckedChange: (checked: boolean) => void
  /** The model is not known to accept this param. The field still works. */
  unsupported?: boolean
  disabled?: boolean
  className?: string
}) {
  const t = useT()
  return (
    <div className={cn('flex min-w-0 items-start gap-2.5', className)}>
      <Checkbox
        id={id}
        checked={checked}
        onCheckedChange={(next) => onCheckedChange(next === true)}
        disabled={disabled}
        className="mt-0.5"
      />
      <div className="min-w-0 space-y-1">
        <Label htmlFor={id} className="text-[13px]">
          {label}
        </Label>
        {hint ? (
          <p className="text-[12px] text-muted-foreground">{hint}</p>
        ) : null}
        {unsupported ? (
          <p className="text-[12px] text-muted-foreground">
            {t('Not listed as supported by this model')}
          </p>
        ) : null}
      </div>
    </div>
  )
}

/** A number within the API's limits. Left empty, the param is not sent. */
export function NumberParamInput({
  id,
  value,
  onChange,
  min,
  max,
  step,
  invalid = false,
  disabled = false,
}: {
  id?: string
  value: string
  onChange: (value: string) => void
  min: number
  max?: number
  step: number
  invalid?: boolean
  disabled?: boolean
}) {
  const t = useT()
  const placeholder =
    max === undefined
      ? t('{min} or more').replace('{min}', String(min))
      : t('{min} to {max}')
          .replace('{min}', String(min))
          .replace('{max}', max.toLocaleString(getIntlLocale()))
  return (
    <Input
      id={id}
      type="number"
      inputMode="decimal"
      value={value}
      disabled={disabled}
      onChange={(event) => onChange(event.target.value)}
      min={min}
      max={max}
      step={step}
      placeholder={placeholder}
      aria-invalid={invalid || undefined}
      className="h-9 text-[13px]"
    />
  )
}

/**
 * A param the API takes as a free string: any value can be typed, and the
 * ones its docs name are offered as suggestions.
 */
export function SuggestionInput({
  id,
  value,
  onChange,
  suggestions,
  maxLength,
  placeholder,
  disabled = false,
}: {
  id: string
  value: string
  onChange: (value: string) => void
  suggestions: readonly string[]
  maxLength?: number
  placeholder?: string
  disabled?: boolean
}) {
  const listId = `${id}-suggestions`
  return (
    <>
      <Input
        id={id}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        list={listId}
        maxLength={maxLength}
        placeholder={placeholder}
        autoComplete="off"
        spellCheck={false}
        dir="ltr"
        className="h-9 font-mono text-[13px]"
      />
      <datalist id={listId}>
        {suggestions.map((suggestion) => (
          <option key={suggestion} value={suggestion} />
        ))}
      </datalist>
    </>
  )
}

/** A switch with its label and what it does, as the execution drawer has them. */
export function SwitchRow({
  id,
  label,
  description,
  checked,
  onCheckedChange,
  disabled = false,
  disabledTooltip,
}: {
  id: string
  label: string
  description: string
  checked: boolean
  onCheckedChange: (checked: boolean) => void
  disabled?: boolean
  /** Why the switch can't be used, shown on hover while it is disabled. */
  disabledTooltip?: string | null
}) {
  const control = (
    <Switch
      id={id}
      checked={checked}
      disabled={disabled}
      onCheckedChange={onCheckedChange}
      className="shrink-0"
    />
  )
  return (
    <div className="flex items-center justify-between gap-4">
      <div className="min-w-0">
        <Label htmlFor={id} className="text-[14px] font-medium">
          {label}
        </Label>
        <p className="mt-1 text-[13px] text-muted-foreground">{description}</p>
      </div>
      {disabled && disabledTooltip ? (
        <Tooltip>
          <TooltipTrigger asChild>
            <span tabIndex={0} className="inline-flex shrink-0">
              {control}
            </span>
          </TooltipTrigger>
          <TooltipContent className="max-w-xs text-[12px]">
            {disabledTooltip}
          </TooltipContent>
        </Tooltip>
      ) : (
        control
      )}
    </div>
  )
}

/** JSON a field can be filled with in one click, as a row of small buttons. */
export function JsonSampleChips({
  samples,
  onPick,
  disabled = false,
}: {
  samples: readonly JsonSample[]
  onPick: (json: string) => void
  disabled?: boolean
}) {
  const t = useT()
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <span className="text-[12px] text-muted-foreground">{t('Samples')}</span>
      {samples.map((sample) => (
        <Button
          key={sample.label}
          type="button"
          variant="outline"
          size="sm"
          className="h-6 rounded-full px-2.5 text-[12px] font-normal"
          disabled={disabled}
          onClick={() => onPick(formatJsonSample(sample.schema))}
        >
          {t(sample.label)}
        </Button>
      ))}
    </div>
  )
}
