import { useState } from 'react'
import { AIGuardrailType, ID, type Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { IdInput } from '@/components/ui/id-input'
import { Input } from '@/components/ui/input'
import { InputTags } from '@/components/ui/input-tags'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import {
  AI_GUARDRAIL_ACTIONS,
  AI_GUARDRAIL_LIST_FIELDS,
  AI_GUARDRAIL_LIST_LIMITS,
  AI_GUARDRAIL_TARGETS,
  AI_GUARDRAIL_TYPES,
  AI_PERSONAL_DATA_REDACT_DESCRIPTION,
  AI_PERSONAL_DATA_TYPES,
  getAIGuardrailChanges,
  getAIGuardrailType,
  getAIGuardrailValues,
  isAIGuardrailComplete,
  refusesStreams,
  RESERVED_GUARDRAIL_IDS,
  type AIGuardrailValues,
} from '@/lib/ai/guardrails'
import {
  isValidCustomId,
  MAX_CUSTOM_ID_LENGTH,
} from '@/lib/ai/param-validation'
import { useT } from '@/lib/i18n/translate'
import {
  useCreateAIGuardrail,
  useUpdateAIGuardrail,
} from '@/lib/react-query/hooks'
import {
  getAppwriteErrorInfo,
  getErrorMessage,
} from '@/lib/utils/error-formatting'
import { DisabledTooltip } from '../../_components/DisabledTooltip'
import { FormField } from '../../_components/GenerationFormFields'
import {
  GenerationErrorAlert,
  GenerationNote,
} from '../../_components/GenerationNotices'
import { GuardrailType } from '../../_components/GuardrailCells'
import { GuardrailUsedBy } from './GuardrailUsedBy'

const MAX_NAME_LENGTH = 128

const OPTION_CLASS =
  'flex cursor-pointer items-start gap-3 rounded-lg border border-border px-3 py-2.5 has-[button:disabled]:cursor-not-allowed has-[button:disabled]:opacity-60'

interface GuardrailDrawerProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  /** The guardrail to update. Without one the drawer creates a guardrail. */
  guardrail: Models.AiGuardrail | null
  existingIds: string[]
  /** Without it the drawer only shows the guardrail. */
  canWrite: boolean
}

/** Creates a guardrail, by its type, or updates one. */
export function GuardrailDrawer({
  open,
  onOpenChange,
  guardrail,
  ...props
}: GuardrailDrawerProps) {
  const t = useT()

  // What it was opened on stays while the drawer slides out.
  const [shown, setShown] = useState(guardrail)
  if (open && guardrail !== shown) setShown(guardrail)

  return (
    <BaseDrawer
      open={open}
      onOpenChange={onOpenChange}
      title={shown ? t('Update guardrail') : t('Create guardrail')}
      description={t(
        'A guardrail checks text generations of the API keys, functions and sites you add it to.',
      )}
      maxWidth="sm:max-w-xl"
      disableAutoFocus
    >
      <GuardrailForm
        key={shown?.$id ?? 'create'}
        guardrail={shown}
        onClose={() => onOpenChange(false)}
        {...props}
      />
    </BaseDrawer>
  )
}

function GuardrailForm({
  projectId,
  guardrail,
  existingIds,
  canWrite,
  onClose,
}: Omit<GuardrailDrawerProps, 'open' | 'onOpenChange'> & {
  onClose: () => void
}) {
  const t = useT()
  const createMutation = useCreateAIGuardrail(projectId)
  const updateMutation = useUpdateAIGuardrail(projectId)

  const [type, setType] = useState(guardrail?.type ?? AIGuardrailType.Secrets)
  const [guardrailId, setGuardrailId] = useState<string>()
  const [values, setValues] = useState(() => getAIGuardrailValues(guardrail))
  const update = (patch: Partial<AIGuardrailValues>) =>
    setValues((previous) => ({ ...previous, ...patch }))

  const isPending = createMutation.isPending || updateMutation.isPending
  const disabled = isPending || !canWrite
  const error = createMutation.error ?? updateMutation.error
  const changes = guardrail ? getAIGuardrailChanges(guardrail, values) : null
  const idError = !guardrailId
    ? null
    : RESERVED_GUARDRAIL_IDS.includes(guardrailId)
      ? t('This ID is reserved by Appwrite. Choose another one.')
      : !guardrail && existingIds.includes(guardrailId)
        ? t('A guardrail with this ID already exists.')
        : null
  const canSubmit =
    !disabled &&
    isAIGuardrailComplete(type, values) &&
    (changes
      ? Object.keys(changes).length > 0
      : isValidCustomId(guardrailId) && idError === null)

  const handleSubmit = () => {
    if (!canSubmit || !values.action) return
    if (guardrail && changes) {
      const { action, ...rest } = changes
      updateMutation.mutate(
        {
          type: guardrail.type,
          guardrailId: guardrail.$id,
          ...rest,
          ...(action ? { action } : {}),
        },
        {
          onSuccess: () => {
            toast.success(t('Guardrail updated'))
            onClose()
          },
        },
      )
      return
    }
    const list = AI_GUARDRAIL_LIST_FIELDS[type]
    createMutation.mutate(
      {
        type,
        guardrailId: guardrailId || ID.unique(),
        name: values.name.trim(),
        ...(list ? { [list]: values[list] } : {}),
        action: values.action,
        targets: values.targets,
      },
      {
        onSuccess: () => {
          toast.success(
            t(
              'Guardrail created. Add it to an API key, function or site to use it.',
            ),
          )
          onClose()
        },
      },
    )
  }

  return (
    <form
      className="flex min-h-0 flex-1 flex-col"
      onSubmit={(event) => {
        event.preventDefault()
        handleSubmit()
      }}
    >
      <div className="shrink-0 border-t border-border" />
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="space-y-5 px-6 py-6">
          {error ? (
            <GenerationErrorAlert
              type={getAppwriteErrorInfo(error).type}
              message={getErrorMessage(
                error,
                guardrail
                  ? t('Failed to update guardrail')
                  : t('Failed to create guardrail'),
              )}
            />
          ) : null}

          <div className="space-y-2">
            {guardrail ? (
              <div className="flex flex-wrap items-center justify-between gap-2">
                <GuardrailType type={guardrail.type} />
                <CopyableId id={guardrail.$id} size="xs" />
              </div>
            ) : (
              <Tabs
                value={type}
                onValueChange={(next) => setType(next as AIGuardrailType)}
              >
                <TabsList className="grid h-auto w-full grid-cols-2 sm:h-9 sm:grid-cols-4">
                  {AI_GUARDRAIL_TYPES.map(({ id, label, icon: Icon }) => (
                    <TabsTrigger
                      key={id}
                      value={id}
                      disabled={disabled}
                      className="text-[13px]"
                    >
                      <Icon className="size-3.5" />
                      {t(label)}
                    </TabsTrigger>
                  ))}
                </TabsList>
              </Tabs>
            )}
            <p className="text-[13px] text-muted-foreground">
              {t(getAIGuardrailType(type)?.description ?? '')}
            </p>
          </div>

          <FormField id="ai-guardrail-name" label={t('Name')}>
            <Input
              id="ai-guardrail-name"
              value={values.name}
              onChange={(event) => update({ name: event.target.value })}
              maxLength={MAX_NAME_LENGTH}
              disabled={disabled}
              className="h-9 text-[13px]"
            />
          </FormField>

          {guardrail ? null : (
            <FormField
              id="ai-guardrail-id"
              label={t('Guardrail ID')}
              error={idError}
            >
              <IdInput
                id="ai-guardrail-id"
                value={guardrailId}
                onChange={setGuardrailId}
                maxLength={MAX_CUSTOM_ID_LENGTH}
                disabled={disabled}
                placeholder={t('Leave blank to auto-generate')}
              />
            </FormField>
          )}

          <ListField
            type={type}
            values={values}
            onChange={update}
            disabled={disabled}
          />

          <FormField label={t('When it finds something')}>
            <RadioGroup
              value={values.action ?? ''}
              onValueChange={(action) =>
                update({ action: action as AIGuardrailValues['action'] })
              }
              aria-label={t('When it finds something')}
              className="gap-2"
              disabled={disabled}
            >
              {AI_GUARDRAIL_ACTIONS.map((action) => (
                <label key={action.id} className={OPTION_CLASS}>
                  <RadioGroupItem
                    value={action.id}
                    className="mt-0.5"
                    aria-label={t(action.label)}
                  />
                  <OptionText
                    label={action.label}
                    description={
                      action.id === 'redact' &&
                      type === AIGuardrailType.PersonalData
                        ? AI_PERSONAL_DATA_REDACT_DESCRIPTION
                        : action.description
                    }
                  />
                </label>
              ))}
            </RadioGroup>
          </FormField>

          {/* Next to both choices that cause it, so either one shows it. */}
          {values.action &&
          refusesStreams({ action: values.action, targets: values.targets }) ? (
            <GenerationNote>
              {t(
                'Streamed requests will fail: a stream sends the answer before it can be checked. To keep them working, use Flag or check the input only.',
              )}
            </GenerationNote>
          ) : null}

          <FormField label={t('What it checks')}>
            <div className="grid gap-2 sm:grid-cols-2">
              {AI_GUARDRAIL_TARGETS.map((target) => (
                <label key={target.id} className={OPTION_CLASS}>
                  <Checkbox
                    checked={values.targets.includes(target.id)}
                    onCheckedChange={(checked) =>
                      update({
                        targets:
                          checked === true
                            ? [...values.targets, target.id]
                            : values.targets.filter((id) => id !== target.id),
                      })
                    }
                    className="mt-0.5"
                    aria-label={t(target.label)}
                    disabled={disabled}
                  />
                  <OptionText
                    label={target.label}
                    description={target.description}
                  />
                </label>
              ))}
            </div>
          </FormField>

          {guardrail ? (
            <GuardrailUsedBy
              projectId={projectId}
              guardrailId={guardrail.$id}
            />
          ) : null}
        </div>
      </div>

      <div className="flex shrink-0 items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
        <DisabledTooltip
          tooltip={
            canWrite
              ? undefined
              : t("You don't have permission to update guardrails.")
          }
        >
          <Button type="submit" disabled={!canSubmit}>
            {guardrail ? t('Update') : t('Create')}
          </Button>
        </DisabledTooltip>
        <Button type="button" variant="outline" onClick={onClose}>
          {canWrite ? t('Cancel') : t('Close')}
        </Button>
      </div>
    </form>
  )
}

function OptionText({
  label,
  description,
}: {
  label: string
  description: string
}) {
  const t = useT()
  return (
    <span className="min-w-0">
      <span className="block text-[13px] text-foreground">{t(label)}</span>
      <span className="block text-[12px] text-muted-foreground">
        {t(description)}
      </span>
    </span>
  )
}

/** What the guardrail looks for: the field only its type has. Secrets have none. */
function ListField({
  type,
  values,
  onChange,
  disabled,
}: {
  type: AIGuardrailType
  values: AIGuardrailValues
  onChange: (patch: Partial<AIGuardrailValues>) => void
  disabled: boolean
}) {
  const t = useT()
  const field = AI_GUARDRAIL_LIST_FIELDS[type]
  if (!field) return null

  if (field === 'personalDataTypes') {
    const selected = values.personalDataTypes
    return (
      <FormField
        label={t('Personal data to find')}
        hint={t(
          'Card numbers, IBANs and other values with a checksum are found only when it is correct.',
        )}
      >
        <div className="grid gap-2 sm:grid-cols-2">
          {AI_PERSONAL_DATA_TYPES.map((item) => (
            <label key={item.id} className={OPTION_CLASS}>
              <Checkbox
                checked={selected.includes(item.id)}
                onCheckedChange={(checked) =>
                  onChange({
                    personalDataTypes:
                      checked === true
                        ? [...selected, item.id]
                        : selected.filter((id) => id !== item.id),
                  })
                }
                disabled={disabled}
              />
              <span className="text-[13px] leading-4 text-foreground">
                {t(item.label)}
              </span>
            </label>
          ))}
        </div>
      </FormField>
    )
  }

  const isRegex = field === 'regexPatterns'
  const { max, maxLength } = AI_GUARDRAIL_LIST_LIMITS[field]
  return (
    <FormField
      id="ai-guardrail-list"
      label={isRegex ? t('Patterns') : t('Words')}
      hint={
        isRegex ? (
          <CodeHint
            text={t(
              'PCRE regular expressions, such as {example}. Case-sensitive, unless a pattern starts with {flag}.',
            )}
            codes={{ '{example}': 'ORD-[0-9]{8}', '{flag}': '(?i)' }}
          />
        ) : (
          t('Each entry can have spaces, such as a company name.')
        )
      }
    >
      <InputTags
        id="ai-guardrail-list"
        value={values[field]}
        onChange={(list) => onChange({ [field]: list })}
        placeholder={
          isRegex
            ? t('Type a pattern and press Enter')
            : t('Type a word or phrase and press Enter')
        }
        maxTagLength={maxLength}
        validateTag={() =>
          values[field].length >= max
            ? t('You can add at most {count}.').replace('{count}', String(max))
            : null
        }
        disabled={disabled}
      />
    </FormField>
  )
}

/** A translated sentence with code in it. */
function CodeHint({
  text,
  codes,
}: {
  text: string
  codes: Record<string, string>
}) {
  return text.split(/(\{\w+\})/).map((part, index) =>
    codes[part] ? (
      <code
        key={index}
        dir="ltr"
        className="font-mono text-[11px] text-foreground"
      >
        {codes[part]}
      </code>
    ) : (
      part
    ),
  )
}
