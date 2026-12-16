import { useEffect, useState } from 'react'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import {
  SettingsCard,
  UpdateButton,
  useProviderSettingsUpdate,
  type ProviderSettingsCardProps,
} from './SettingsCard'

/** Limits of the update provider routes. */
const MAX_NAME_LENGTH = 128
const MAX_API_KEY_LENGTH = 1024
const MAX_ENDPOINT_LENGTH = 2048

const INPUT_CLASS =
  'h-9 border-border bg-background text-[13px] text-foreground placeholder:text-muted-foreground focus:border-border focus:ring-0'

export function ProviderNameCard(props: ProviderSettingsCardProps) {
  const { provider, canWrite } = props
  const t = useT()
  const { update, isPending } = useProviderSettingsUpdate(props)
  const [name, setName] = useState(provider.name)

  useEffect(() => {
    setName(provider.name)
  }, [provider.name])

  const trimmed = name.trim()

  return (
    <SettingsCard
      title={t('Name')}
      description={t(
        'Shown in the Console wherever the provider is listed. Generations keep naming it by its ID.',
      )}
      footer={
        <UpdateButton
          canWrite={canWrite}
          disabled={!trimmed || trimmed === provider.name || isPending}
          onClick={() => update({ name: trimmed }, t('Provider name updated'))}
        />
      }
    >
      <Input
        id="gateway-provider-name"
        value={name}
        onChange={(event) => setName(event.target.value)}
        placeholder={t('Provider name')}
        maxLength={MAX_NAME_LENGTH}
        disabled={!canWrite || isPending}
        className={cn('max-w-sm', INPUT_CLASS)}
      />
    </SettingsCard>
  )
}

export function ProviderStatusCard(props: ProviderSettingsCardProps) {
  const { provider, canWrite } = props
  const t = useT()
  const { update, isPending } = useProviderSettingsUpdate(props)
  const [enabled, setEnabled] = useState(provider.enabled)

  useEffect(() => {
    setEnabled(provider.enabled)
  }, [provider.enabled])

  return (
    <SettingsCard
      title={t('Status')}
      description={t(
        'A disabled provider refuses generations and does not list its models.',
      )}
      footer={
        <UpdateButton
          canWrite={canWrite}
          disabled={enabled === provider.enabled || isPending}
          onClick={() =>
            update(
              { enabled },
              enabled ? t('Provider enabled') : t('Provider disabled'),
            )
          }
        />
      }
    >
      <div className="flex items-center gap-3">
        <Switch
          id="gateway-provider-enabled"
          checked={enabled}
          onCheckedChange={setEnabled}
          disabled={!canWrite || isPending}
        />
        <Label
          htmlFor="gateway-provider-enabled"
          className="text-[13px] text-foreground"
        >
          {enabled ? t('Enabled') : t('Disabled')}
        </Label>
      </div>
    </SettingsCard>
  )
}

export function ProviderApiKeyCard(props: ProviderSettingsCardProps) {
  const { provider, canWrite } = props
  const t = useT()
  const { update, isPending } = useProviderSettingsUpdate(props)
  const [apiKey, setApiKey] = useState('')
  const trimmed = apiKey.trim()

  return (
    <SettingsCard
      title={t('API key')}
      description={t(
        'The key is stored encrypted and never shown again. Only its first and last characters are kept to tell keys apart.',
      )}
      footer={
        <UpdateButton
          canWrite={canWrite}
          disabled={!trimmed || isPending}
          onClick={() =>
            update({ apiKey: trimmed }, t('API key updated'), () =>
              setApiKey(''),
            )
          }
        />
      }
    >
      <div className="space-y-4">
        <div>
          <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
            {t('Current key')}
          </p>
          <p className="font-mono text-[13px] text-foreground">
            {provider.hint || '-'}
          </p>
        </div>
        <div>
          <Label
            htmlFor="gateway-provider-replace-key"
            className="text-[13px] font-medium text-foreground"
          >
            {t('Replace key')}
          </Label>
          <Input
            id="gateway-provider-replace-key"
            type="password"
            value={apiKey}
            onChange={(event) => setApiKey(event.target.value)}
            maxLength={MAX_API_KEY_LENGTH}
            autoComplete="new-password"
            disabled={!canWrite || isPending}
            className={cn('mt-1.5 max-w-sm', INPUT_CLASS)}
          />
          <p className="mt-1 text-[12px] text-muted-foreground">
            {t(
              'The new key is checked with the provider before it replaces the old one.',
            )}
          </p>
        </div>
      </div>
    </SettingsCard>
  )
}

/** Custom providers only: the other types have a fixed endpoint. */
export function ProviderEndpointCard(props: ProviderSettingsCardProps) {
  const { provider, canWrite } = props
  const t = useT()
  const { update, isPending } = useProviderSettingsUpdate(props)
  const [endpoint, setEndpoint] = useState(provider.endpoint)

  useEffect(() => {
    setEndpoint(provider.endpoint)
  }, [provider.endpoint])

  const trimmed = endpoint.trim()

  return (
    <SettingsCard
      title={t('Endpoint')}
      description={t(
        "The base URL of the provider's OpenAI-compatible API, as Appwrite detected it.",
      )}
      footer={
        <UpdateButton
          canWrite={canWrite}
          disabled={!trimmed || trimmed === provider.endpoint || isPending}
          onClick={() => update({ endpoint: trimmed }, t('Endpoint updated'))}
        />
      }
    >
      <Input
        id="gateway-provider-endpoint"
        type="url"
        value={endpoint}
        onChange={(event) => setEndpoint(event.target.value)}
        placeholder="https://api.example.com/v1"
        maxLength={MAX_ENDPOINT_LENGTH}
        autoComplete="off"
        disabled={!canWrite || isPending}
        className={cn('max-w-lg font-mono', INPUT_CLASS)}
      />
      <p className="mt-1 text-[12px] text-muted-foreground">
        {t(
          'It must be a public HTTPS URL. A new one is checked with the stored key, and its base URL is detected again.',
        )}
      </p>
    </SettingsCard>
  )
}
