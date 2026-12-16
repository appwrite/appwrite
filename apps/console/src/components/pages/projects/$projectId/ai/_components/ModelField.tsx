import { memo, useId } from 'react'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import type { AIGenerationType } from '@/lib/appwrite/ai'
import { AI_PARAM_LIMITS } from '@/lib/ai/generations'
import { useT } from '@/lib/i18n/translate'

/** Kept apart so typing a model doesn't render a long list again. */
const ModelSuggestions = memo(function ModelSuggestions({
  id,
  suggestions,
}: {
  id: string
  suggestions: string[]
}) {
  return (
    <datalist id={id}>
      {suggestions.map((suggestion) => (
        <option key={suggestion} value={suggestion} />
      ))}
    </datalist>
  )
})

type ModelFieldProps = {
  type: AIGenerationType
  value: string
  onChange: (value: string) => void
  /** Models to offer, as `<providerId>/<model>`. Any other can be typed. */
  suggestions: string[]
  /** Why the API is likely to refuse the model. Never blocks the request. */
  warning?: string | null
  disabled?: boolean
}

/**
 * The model of a generation. The API takes it as a free string, so this is a
 * text field with suggestions, never a list to pick from.
 */
export function ModelField({
  type,
  value,
  onChange,
  suggestions,
  warning,
  disabled = false,
}: ModelFieldProps) {
  const t = useT()
  const id = useId()
  const listId = `${id}-suggestions`

  return (
    <div className="space-y-2">
      <Label htmlFor={id} className="text-[13px]">
        {t('Model')}
      </Label>
      <Input
        id={id}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        list={listId}
        maxLength={AI_PARAM_LIMITS.model.maxLength}
        placeholder="<providerId>/<model>"
        autoComplete="off"
        spellCheck={false}
        dir="ltr"
        className="h-9 font-mono text-[13px]"
      />
      <ModelSuggestions id={listId} suggestions={suggestions} />
      {warning ? (
        <p className="text-[12px] text-amber-600 dark:text-amber-400">
          {warning}
        </p>
      ) : null}
      {type !== 'text' ? (
        <p className="text-[12px] text-muted-foreground">
          {t(
            'The API lists text models only, so type the model by hand, as <providerId>/<model>.',
          )}
        </p>
      ) : null}
    </div>
  )
}
