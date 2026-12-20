import { memo, useId } from 'react'
import { Link } from '@tanstack/react-router'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { AI_PARAM_LIMITS, type AIGenerationType } from '@/lib/ai/generations'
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

/** English source copy; translated at render. */
const NO_MODELS_HINTS: Record<AIGenerationType, string> = {
  text: 'No provider of this project lists a text model.',
  image: 'No provider of this project lists an image model.',
  speech: 'No provider of this project lists a speech model.',
  video: 'No provider of this project lists a video model.',
}

type ModelFieldProps = {
  type: AIGenerationType
  value: string
  onChange: (value: string) => void
  /** Models of the type to offer, as `<providerId>/<model>`. Any other can be typed. */
  suggestions: string[]
  /** The providers are listed and none of them has a model of the type. */
  noModels?: boolean
  /** Links the hint shown with `noModels` to adding a provider, when set. */
  addProviderProjectId?: string | null
  /** No model of the type to suggest because a provider's list failed. */
  modelsFailed?: boolean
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
  noModels = false,
  addProviderProjectId,
  modelsFailed = false,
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
      {noModels ? (
        <p className="text-[12px] text-muted-foreground">
          {t(NO_MODELS_HINTS[type])}
          {addProviderProjectId ? (
            <>
              {' '}
              <Link
                to="/projects/$projectId/ai/providers/create"
                params={{ projectId: addProviderProjectId }}
                className="link-neutral"
              >
                {t('Add provider')}
              </Link>
            </>
          ) : null}
        </p>
      ) : null}
      {modelsFailed ? (
        <p className="text-[12px] text-muted-foreground">
          {t('The models could not be listed. You can still type one.')}
        </p>
      ) : null}
    </div>
  )
}
