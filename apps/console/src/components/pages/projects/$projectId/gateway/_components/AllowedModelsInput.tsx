import { useMemo, useState } from 'react'
import { SearchableSelect } from '@/components/global/shared/SearchableSelect'
import { InputTags } from '@/components/ui/input-tags'
import { Label } from '@/components/ui/label'
import {
  GATEWAY_PROVIDER_MAX_MODEL_LENGTH,
  GATEWAY_PROVIDER_MAX_MODELS,
  formatGatewayListTotal,
} from '@/lib/gateway/providers'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { useT } from '@/lib/i18n/translate'
import { useGatewayModels } from '@/lib/react-query/hooks'

/** Models the picker asks the provider for at a time. */
const PICKER_LIMIT = 20
const SEARCH_DEBOUNCE_MS = 300

interface AllowedModelsInputProps {
  projectId: string
  providerId: string
  /** The `models` param: model names or patterns, as free strings. */
  value: string[]
  onChange: (value: string[]) => void
  disabled?: boolean
  /** A disabled provider does not list its models: only the tags are shown. */
  providerEnabled?: boolean
  /**
   * The list the server holds, when `value` is an unsaved edit of it. The
   * provider lists only the models that list allows. Defaults to `value`.
   */
  savedValue?: string[]
  /** A model of the provider's type, for the hint under the field. */
  exampleModel?: string
  /** ID of the tags input, for a label. */
  id?: string
}

/**
 * The allowed models of a provider. The API takes any string, so a name or a
 * pattern can always be typed. The picker under the field only helps: it adds
 * a model the provider lists right now.
 */
export function AllowedModelsInput({
  projectId,
  providerId,
  value,
  onChange,
  disabled = false,
  providerEnabled = true,
  savedValue,
  exampleModel,
  id = 'gateway-provider-models',
}: AllowedModelsInputProps) {
  const t = useT()
  const [search, setSearch] = useState('')
  const debouncedSearch =
    useDebouncedValue(search.trim(), SEARCH_DEBOUNCE_MS) || undefined

  // The first page without a search has the total of what the provider lists.
  // Without a search both hooks read the same query.
  const offered = useGatewayModels(
    projectId,
    providerId,
    0,
    PICKER_LIMIT,
    undefined,
    providerEnabled,
  )
  const results = useGatewayModels(
    projectId,
    providerId,
    0,
    PICKER_LIMIT,
    debouncedSearch,
    providerEnabled,
  )

  // Once a provider has allowed models, it lists only those.
  const isNarrowed = (savedValue ?? value).length > 0
  const atLimit = value.length >= GATEWAY_PROVIDER_MAX_MODELS
  const listFailed = !!offered.error || !!results.error
  const listsNothing =
    offered.isFetched && !offered.error && offered.total === 0
  const showPicker = providerEnabled && !listFailed && !listsNothing
  const pickerId = `${id}-picker`

  const items = useMemo(
    () =>
      results.models
        .filter((model) => !value.includes(model.$id))
        .map((model) => ({ value: model.$id, label: model.$id })),
    [results.models, value],
  )

  const offeredTotal =
    offered.isFetched && !offered.error
      ? formatGatewayListTotal(offered.total)
      : null
  const offeredLabel =
    offeredTotal === null
      ? null
      : isNarrowed
        ? offered.total === 1
          ? t('1 model allowed now')
          : t('{count} models allowed now').replace('{count}', offeredTotal)
        : offered.total === 1
          ? t('1 model offered')
          : t('{count} models offered').replace('{count}', offeredTotal)

  const footerTemplate = debouncedSearch
    ? t('Showing {shown} of {total} matching models')
    : t('Showing {shown} of {total} models')
  const listFooter =
    results.models.length > 0
      ? footerTemplate
          .replace('{shown}', String(results.models.length))
          .replace('{total}', formatGatewayListTotal(results.total))
      : undefined

  const [exampleBefore, exampleAfter = ''] = t(
    'An empty list allows every model. Use * for any characters, for example {example}.',
  ).split('{example}')

  return (
    <div className="space-y-3">
      <InputTags
        id={id}
        value={value}
        onChange={onChange}
        placeholder={t('Type a model name or pattern and press Enter')}
        maxTagLength={GATEWAY_PROVIDER_MAX_MODEL_LENGTH}
        validateTag={() =>
          atLimit
            ? t('A provider can allow at most {count} models.').replace(
                '{count}',
                String(GATEWAY_PROVIDER_MAX_MODELS),
              )
            : null
        }
        disabled={disabled}
      />

      {exampleModel ? (
        <p className="text-[12px] text-muted-foreground">
          {exampleBefore}
          <code dir="ltr" className="font-mono text-[11px] text-foreground">
            {exampleModel}*
          </code>
          {exampleAfter}
        </p>
      ) : null}

      {showPicker ? (
        <div className="space-y-2">
          <div className="flex items-center justify-between gap-3">
            <Label
              htmlFor={pickerId}
              className="text-[12px] font-medium text-muted-foreground"
            >
              {t("Add from the provider's models")}
            </Label>
            {offeredLabel ? (
              <span className="shrink-0 text-[12px] tabular-nums text-muted-foreground">
                {offeredLabel}
              </span>
            ) : null}
          </div>
          <SearchableSelect
            id={pickerId}
            value=""
            onValueChange={(modelId) => {
              if (!modelId || value.includes(modelId) || atLimit) return
              onChange([...value, modelId])
            }}
            items={items}
            placeholder={t('Select a model to add')}
            searchPlaceholder={t('Search models...')}
            emptyMessage={
              debouncedSearch
                ? t('No models match this search')
                : t('Every listed model is already added')
            }
            onSearchChange={setSearch}
            isFetching={results.isFetching}
            listFooter={listFooter}
            disabled={disabled || atLimit}
          />
        </div>
      ) : null}

      {!providerEnabled ? (
        <p className="text-[12px] text-muted-foreground">
          {t('Enable the provider to pick from the models it lists.')}
        </p>
      ) : listFailed ? (
        <p className="text-[12px] text-muted-foreground">
          {t(
            "The provider's models could not be listed. Type model names to add them.",
          )}
        </p>
      ) : isNarrowed ? (
        <p className="text-[12px] text-muted-foreground">
          {t(
            'Suggestions list only the models allowed now. Type any other model name to add it.',
          )}
        </p>
      ) : listsNothing ? (
        <p className="text-[12px] text-muted-foreground">
          {t(
            'This provider does not list its models. Type model names to add them.',
          )}
        </p>
      ) : null}
    </div>
  )
}
