import { useId, type ReactNode } from 'react'
import { ChevronDown } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from '@/components/ui/collapsible'
import { Input } from '@/components/ui/input'
import { InputTags } from '@/components/ui/input-tags'
import { Textarea } from '@/components/ui/textarea'
import type { AIGenerationType } from '@/lib/ai/generations'
import { formatParamError } from '@/lib/ai/param-validation'
import {
  AI_SAFETY_IDENTIFIER_PARAM,
  AI_TEXT_PARAM_FIELDS,
  AI_TEXT_PARAM_GROUPS,
  type AITextParamField,
  type AITextParamKey,
  type AITextParamValue,
  type AITextParamValues,
} from '@/lib/ai/text-params'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import type { CreateGenerationErrors } from './create-generation-form'
import {
  CheckboxField,
  EnumSelect,
  FormField,
  JsonSampleChips,
  NumberParamInput,
} from './GenerationFormFields'

/** Fields with room for long values take the whole row. */
const isWide = (field: AITextParamField) =>
  field.kind === 'json' || field.kind === 'tags' || field.kind === 'text'

function ParamField({
  field,
  idPrefix,
  value,
  onChange,
  error,
  unsupported,
  disabled,
}: {
  field: AITextParamField
  idPrefix: string
  value: AITextParamValue
  onChange: (value: AITextParamValue) => void
  error?: string | null
  unsupported: boolean
  disabled: boolean
}) {
  const t = useT()
  const id = `${idPrefix}-${field.key}`
  const text = typeof value === 'string' ? value : ''

  let control: ReactNode
  if (field.kind === 'number') {
    control = (
      <NumberParamInput
        id={id}
        value={text}
        onChange={onChange}
        min={field.min}
        max={field.max}
        step={field.step}
        invalid={!!error}
        disabled={disabled}
      />
    )
  } else if (field.kind === 'enum') {
    control = (
      <EnumSelect
        id={id}
        value={text}
        onChange={onChange}
        options={field.options}
        disabled={disabled}
      />
    )
  } else if (field.kind === 'boolean') {
    // A checkbox carries its own label, so it is the whole field.
    return (
      <CheckboxField
        id={id}
        label={t(field.label)}
        hint={field.hint ? t(field.hint) : undefined}
        checked={text === 'true'}
        onCheckedChange={(checked) => onChange(String(checked))}
        unsupported={unsupported}
        disabled={disabled}
      />
    )
  } else if (field.kind === 'tags') {
    const tags = Array.isArray(value) ? value : []
    control = (
      <InputTags
        id={id}
        value={tags}
        onChange={onChange}
        placeholder={t('Enter values and press Enter')}
        maxTagLength={field.maxLength}
        validateTag={() =>
          tags.length >= field.maxItems
            ? t('You can add up to {count} values.').replace(
                '{count}',
                String(field.maxItems),
              )
            : null
        }
        disabled={disabled}
      />
    )
  } else if (field.kind === 'json') {
    control = (
      <Textarea
        id={id}
        value={text}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        placeholder={field.placeholder}
        spellCheck={false}
        dir="ltr"
        aria-invalid={!!error || undefined}
        className="max-h-72 min-h-[100px] resize-y font-mono text-[13px]"
        rows={4}
      />
    )
    if (field.samples) {
      control = (
        <>
          <JsonSampleChips
            samples={field.samples}
            onPick={onChange}
            disabled={disabled}
          />
          {control}
        </>
      )
    }
  } else {
    control = (
      <Input
        id={id}
        value={text}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        maxLength={field.maxLength}
        autoComplete="off"
        className="h-9 text-[13px]"
      />
    )
  }

  return (
    <FormField
      id={id}
      label={t(field.label)}
      hint={field.hint ? t(field.hint) : undefined}
      error={error}
      unsupported={unsupported}
      className={cn(isWide(field) && 'sm:col-span-2')}
    >
      {control}
    </FormField>
  )
}

/**
 * The optional params of the picked type, collapsed until they are asked
 * for: every other param of a text generation, by group, and the safety
 * identifier that all types take. Only the fields filled in are sent.
 */
export function AdvancedParams({
  type,
  open,
  onOpenChange,
  values,
  onChange,
  errors,
  supportedParameters,
  tools,
  disabled,
}: {
  type: AIGenerationType
  open: boolean
  onOpenChange: (open: boolean) => void
  values: AITextParamValues
  onChange: (key: AITextParamKey, value: AITextParamValue) => void
  errors: CreateGenerationErrors
  /** Params the text model is known to accept. Left out while unknown. */
  supportedParameters?: string[]
  /** The form of the tools, first among the params of tools. */
  tools?: ReactNode
  disabled: boolean
}) {
  const t = useT()
  const idPrefix = useId()

  const renderField = (field: AITextParamField) => {
    const error = errors[field.key]
    return (
      <ParamField
        key={field.key}
        field={field}
        idPrefix={idPrefix}
        value={values[field.key]}
        onChange={(value) => onChange(field.key, value)}
        error={error ? formatParamError(error, t) : null}
        unsupported={
          type === 'text' &&
          supportedParameters !== undefined &&
          !supportedParameters.includes(field.key)
        }
        disabled={disabled}
      />
    )
  }

  return (
    <Collapsible open={open} onOpenChange={onOpenChange}>
      <CollapsibleTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="h-9 gap-1.5 px-0 text-[13px] text-muted-foreground hover:text-foreground"
        >
          <ChevronDown
            className={cn(
              'h-4 w-4 transition-transform duration-200',
              open && '-rotate-180',
            )}
          />
          {t('Advanced')}
        </Button>
      </CollapsibleTrigger>
      <CollapsibleContent className="space-y-6 pt-3">
        {type === 'text' ? (
          AI_TEXT_PARAM_GROUPS.map((group) => (
            <div key={group.id} className="space-y-3">
              <p className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                {t(group.label)}
              </p>
              <div className="grid gap-4 sm:grid-cols-2">
                {group.id === 'tools' ? tools : null}
                {AI_TEXT_PARAM_FIELDS.filter(
                  (field) => field.group === group.id,
                ).map(renderField)}
              </div>
            </div>
          ))
        ) : (
          <div className="grid gap-4 sm:grid-cols-2">
            {renderField(AI_SAFETY_IDENTIFIER_PARAM)}
          </div>
        )}
      </CollapsibleContent>
    </Collapsible>
  )
}
