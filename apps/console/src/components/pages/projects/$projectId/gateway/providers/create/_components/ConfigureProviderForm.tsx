import { useState } from 'react'
import { AlertCircle, ChevronDown } from 'lucide-react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from '@/components/ui/collapsible'
import { IdInput } from '@/components/ui/id-input'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import type { GatewayProviderCreateType } from '@/lib/appwrite/gateway'
import { RESERVED_PROVIDER_IDS } from '@/lib/gateway/providers'
import { useT, type Translator } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import {
  getAppwriteErrorInfo,
  getErrorMessage,
} from '@/lib/utils/error-formatting'
import {
  DataTermsFields,
  type DataTermsValue,
} from '../../../_components/DataTermsFields'

/** Limits of the create provider routes. */
const MAX_NAME_LENGTH = 128
const MAX_PROVIDER_ID_LENGTH = 36
const MAX_ENDPOINT_LENGTH = 2048
const MAX_API_KEY_LENGTH = 1024

export type ConfigureProviderValues = {
  name: string
  /** Custom provider ID. Undefined asks the server for a unique one. */
  providerId: string | undefined
  /** Custom providers only. */
  endpoint: string
  apiKey: string
  terms: DataTermsValue
}

/** A custom ID as the API takes it: a-z, A-Z, 0-9, period, hyphen and underscore, no leading special char. */
export function isValidProviderId(providerId: string | undefined): boolean {
  if (!providerId) return true
  return (
    providerId.length <= MAX_PROVIDER_ID_LENGTH &&
    /^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(providerId)
  )
}

/** Why the API would refuse a well-formed provider ID, before it is asked. */
export function getProviderIdError(
  providerId: string | undefined,
  existingIds: string[],
  t: Translator,
): string | null {
  if (!providerId) return null
  if ((RESERVED_PROVIDER_IDS as readonly string[]).includes(providerId)) {
    return t('This ID is reserved by Appwrite. Choose another one.')
  }
  if (existingIds.includes(providerId)) {
    return t('A provider with this ID already exists.')
  }
  return null
}

interface ConfigureProviderFormProps {
  /** ID of the form element, so the wizard's footer button can submit it. */
  formId: string
  type: GatewayProviderCreateType
  values: ConfigureProviderValues
  onChange: (values: ConfigureProviderValues) => void
  onSubmit: () => void
  /** Why the provider ID can't be used. */
  providerIdError: string | null
  /** The error the create request failed with. */
  error: unknown
  disabled?: boolean
}

/** Second step of the wizard: the params of the create provider route. */
export function ConfigureProviderForm({
  formId,
  type,
  values,
  onChange,
  onSubmit,
  providerIdError,
  error,
  disabled = false,
}: ConfigureProviderFormProps) {
  const t = useT()
  const [advancedOpen, setAdvancedOpen] = useState(false)
  const errorType = error ? getAppwriteErrorInfo(error).type : null
  const [modelBefore, modelAfter = ''] = t(
    'Models of this provider are called as {model}. The ID cannot be changed later.',
  ).split('{model}')

  return (
    <form
      id={formId}
      className="w-full space-y-4"
      onSubmit={(event) => {
        event.preventDefault()
        onSubmit()
      }}
    >
      {error ? (
        <Alert variant="destructive" className="border-destructive/30">
          <AlertCircle className="h-4 w-4" />
          <AlertDescription className="text-[13px]">
            {errorType ? (
              <code className="font-mono text-[12px]">{errorType}</code>
            ) : null}
            <p>{getErrorMessage(error, t('Could not create provider'))}</p>
          </AlertDescription>
        </Alert>
      ) : null}

      <div className="space-y-2">
        <Label htmlFor="gateway-provider-name">
          {t('Name')}
          <RequiredMark />
        </Label>
        <Input
          id="gateway-provider-name"
          value={values.name}
          onChange={(event) =>
            onChange({ ...values, name: event.target.value })
          }
          maxLength={MAX_NAME_LENGTH}
          disabled={disabled}
        />
      </div>

      <div className="space-y-2">
        <Label htmlFor="gateway-provider-id">{t('Provider ID')}</Label>
        <IdInput
          id="gateway-provider-id"
          value={values.providerId}
          onChange={(providerId) => onChange({ ...values, providerId })}
          maxLength={MAX_PROVIDER_ID_LENGTH}
          disabled={disabled}
          placeholder={t('Leave blank to auto-generate')}
        />
        {providerIdError ? (
          <p className="text-[12px] text-destructive">{providerIdError}</p>
        ) : null}
        <p className="text-[12px] text-muted-foreground">
          {modelBefore}
          <code dir="ltr" className="font-mono text-[11px] text-foreground">
            {values.providerId || '<providerId>'}/&lt;model&gt;
          </code>
          {modelAfter}
        </p>
      </div>

      {type === 'custom' ? (
        <div className="space-y-2">
          <Label htmlFor="gateway-provider-endpoint">
            {t('Endpoint')}
            <RequiredMark />
          </Label>
          <Input
            id="gateway-provider-endpoint"
            type="url"
            value={values.endpoint}
            onChange={(event) =>
              onChange({ ...values, endpoint: event.target.value })
            }
            placeholder="https://api.example.com/v1"
            maxLength={MAX_ENDPOINT_LENGTH}
            autoComplete="off"
            disabled={disabled}
          />
          <p className="text-[12px] text-muted-foreground">
            {t(
              'A public HTTPS URL of an OpenAI-compatible API. Appwrite detects and stores its base URL.',
            )}
          </p>
        </div>
      ) : null}

      <div className="space-y-2">
        <Label htmlFor="gateway-provider-api-key">
          {t('API key')}
          <RequiredMark />
        </Label>
        <Input
          id="gateway-provider-api-key"
          type="password"
          value={values.apiKey}
          onChange={(event) =>
            onChange({ ...values, apiKey: event.target.value })
          }
          maxLength={MAX_API_KEY_LENGTH}
          autoComplete="new-password"
          disabled={disabled}
        />
        <p className="text-[12px] text-muted-foreground">
          {t(
            'The key is checked with the provider before it is saved, stored encrypted and never shown again.',
          )}
        </p>
      </div>

      <Collapsible open={advancedOpen} onOpenChange={setAdvancedOpen}>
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
                advancedOpen && '-rotate-180',
              )}
            />
            {t('Advanced')}
          </Button>
        </CollapsibleTrigger>
        <CollapsibleContent className="space-y-4 pt-1">
          <p className="text-[12px] text-muted-foreground">
            {t(
              "The project's AI data policy uses these to decide whether the provider may be called. Leave them as they are unless your contract with the provider says otherwise.",
            )}
          </p>
          <DataTermsFields
            value={values.terms}
            onChange={(terms) => onChange({ ...values, terms })}
            disabled={disabled}
            idPrefix="gateway-provider-create"
          />
        </CollapsibleContent>
      </Collapsible>
    </form>
  )
}

function RequiredMark() {
  return <span className="ms-0.5 text-destructive">*</span>
}
