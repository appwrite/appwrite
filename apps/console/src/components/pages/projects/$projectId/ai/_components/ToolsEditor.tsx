import { useId } from 'react'
import { Plus, Trash2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { AI_PARAM_LIMITS } from '@/lib/ai/generations'
import { AI_TOOL_PARAMETER_PRESETS } from '@/lib/ai/json-samples'
import { createToolDraft, type ToolDraft } from '@/lib/ai/message-drafts'
import { useT } from '@/lib/i18n/translate'
import { FormField, JsonSampleChips } from './GenerationFormFields'

/**
 * The tools the model may ask to call, one card each: a name, what it does,
 * its parameters as a JSON Schema, and whether the model must call it.
 */
export function ToolsEditor({
  tools,
  onChange,
  error,
  unsupported,
  disabled,
}: {
  tools: ToolDraft[]
  onChange: (tools: ToolDraft[]) => void
  error?: string | null
  unsupported: boolean
  disabled: boolean
}) {
  const t = useT()
  const idPrefix = useId()

  const update = (key: string, patch: Partial<ToolDraft>) =>
    onChange(
      tools.map((tool) => {
        if (tool.key === key) return { ...tool, ...patch }
        // The model can be made to call one tool only.
        return patch.required ? { ...tool, required: false } : tool
      }),
    )

  return (
    <FormField
      id={`${idPrefix}-tools`}
      label={t('Tools')}
      hint={t('Tools the model may ask to call. Appwrite never runs them.')}
      error={error}
      unsupported={unsupported}
      className="sm:col-span-2"
    >
      {tools.map((tool, index) => {
        const id = `${idPrefix}-${tool.key}`
        return (
          <div
            key={tool.key}
            className="space-y-3 rounded-md border border-border p-3"
          >
            <div className="flex items-center justify-between gap-2">
              <p className="text-[12px] font-medium text-muted-foreground">
                {t('Tool {index}').replace('{index}', String(index + 1))}
              </p>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="h-7 w-7 text-muted-foreground"
                disabled={disabled}
                onClick={() =>
                  onChange(tools.filter((item) => item.key !== tool.key))
                }
                aria-label={t('Remove tool')}
              >
                <Trash2 className="h-3.5 w-3.5" />
              </Button>
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <FormField id={`${id}-name`} label={t('Name')}>
                <Input
                  id={`${id}-name`}
                  value={tool.name}
                  disabled={disabled}
                  onChange={(event) =>
                    update(tool.key, { name: event.target.value })
                  }
                  placeholder="getWeather"
                  maxLength={AI_PARAM_LIMITS.toolName.maxLength}
                  autoComplete="off"
                  spellCheck={false}
                  dir="ltr"
                  className="h-9 font-mono text-[13px]"
                />
              </FormField>
              <FormField id={`${id}-description`} label={t('Description')}>
                <Input
                  id={`${id}-description`}
                  value={tool.description}
                  disabled={disabled}
                  onChange={(event) =>
                    update(tool.key, { description: event.target.value })
                  }
                  placeholder={t('What the tool does')}
                  autoComplete="off"
                  className="h-9 text-[13px]"
                />
              </FormField>
            </div>
            <FormField
              id={`${id}-parameters`}
              label={t('Parameters')}
              optional
              hint={t(
                'A JSON Schema of type object. Left empty, the tool takes none.',
              )}
            >
              <JsonSampleChips
                samples={AI_TOOL_PARAMETER_PRESETS}
                onPick={(parameters) => update(tool.key, { parameters })}
                disabled={disabled}
              />
              <Textarea
                id={`${id}-parameters`}
                value={tool.parameters}
                disabled={disabled}
                onChange={(event) =>
                  update(tool.key, { parameters: event.target.value })
                }
                placeholder='{"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}'
                spellCheck={false}
                dir="ltr"
                className="max-h-60 min-h-[80px] resize-y font-mono text-[13px]"
                rows={3}
              />
            </FormField>
            <div className="flex items-center gap-2.5">
              <Switch
                id={`${id}-required`}
                checked={tool.required}
                onCheckedChange={(required) => update(tool.key, { required })}
                disabled={disabled}
              />
              <label
                htmlFor={`${id}-required`}
                className="text-[13px] text-foreground"
              >
                {t('Required')}
              </label>
              <span className="text-[12px] text-muted-foreground">
                {t('The model must call this tool.')}
              </span>
            </div>
          </div>
        )
      })}
      <div>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-8 text-[13px]"
          disabled={disabled || tools.length >= AI_PARAM_LIMITS.tools.maxItems}
          onClick={() => onChange([...tools, createToolDraft()])}
        >
          <Plus className="me-1.5 h-3.5 w-3.5" />
          {t('Add tool')}
        </Button>
      </div>
    </FormField>
  )
}
