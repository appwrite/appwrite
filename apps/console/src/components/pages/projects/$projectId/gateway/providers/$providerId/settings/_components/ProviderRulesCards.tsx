import { useEffect, useState } from 'react'
import { AlertTriangle } from 'lucide-react'
import type { AIDataPolicy } from '@/lib/appwrite/ai'
import {
  getAIDataPolicyViolation,
  getGatewayProviderTypeInfo,
} from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import { AllowedModelsInput } from '../../../../_components/AllowedModelsInput'
import {
  DataTermsFields,
  type DataTermsValue,
} from '../../../../_components/DataTermsFields'
import {
  SettingsCard,
  UpdateButton,
  useProviderSettingsUpdate,
  type ProviderSettingsCardProps,
} from './SettingsCard'

/** Two lists of models are the same when they name the same models in order. */
function sameModels(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((model, index) => model === b[index])
}

export function ProviderModelsCard(props: ProviderSettingsCardProps) {
  const { projectId, provider, canWrite } = props
  const t = useT()
  const { update, isPending } = useProviderSettingsUpdate(props)
  const [models, setModels] = useState(provider.models)

  // The saved list replaces the edit when it changes. It is compared by its
  // content: every read of the provider returns a new array.
  const savedKey = provider.models.join('\n')
  const [syncedKey, setSyncedKey] = useState(savedKey)
  if (savedKey !== syncedKey) {
    setSyncedKey(savedKey)
    setModels(provider.models)
  }

  return (
    <SettingsCard
      title={t('Allowed models')}
      description={t(
        'Limit which models of this provider can be called. Generations for any other model are refused.',
      )}
      footer={
        <UpdateButton
          canWrite={canWrite}
          disabled={sameModels(models, provider.models) || isPending}
          onClick={() => update({ models }, t('Allowed models updated'))}
        />
      }
    >
      <div className="max-w-2xl">
        <AllowedModelsInput
          projectId={projectId}
          providerId={provider.$id}
          value={models}
          onChange={setModels}
          savedValue={provider.models}
          providerEnabled={provider.enabled}
          exampleModel={
            getGatewayProviderTypeInfo(provider.provider).exampleModel
          }
          disabled={!canWrite || isPending}
        />
      </div>
    </SettingsCard>
  )
}

interface ProviderDataTermsCardProps extends ProviderSettingsCardProps {
  /** The project's AI data policy, which the terms are checked against. */
  policy: Pick<AIDataPolicy, 'retention' | 'regions' | 'training'>
  /** The policy is still being read: nothing is said about it yet. */
  isPolicyLoading: boolean
}

export function ProviderDataTermsCard({
  policy,
  isPolicyLoading,
  ...props
}: ProviderDataTermsCardProps) {
  const { provider, canWrite } = props
  const t = useT()
  const { update, isPending } = useProviderSettingsUpdate(props)
  const savedRegion = provider.region ?? null
  const [terms, setTerms] = useState<DataTermsValue>({
    retention: provider.retention,
    training: provider.training,
    region: savedRegion,
  })

  useEffect(() => {
    setTerms({
      retention: provider.retention,
      training: provider.training,
      region: savedRegion,
    })
  }, [provider.retention, provider.training, savedRegion])

  // Only what changed is sent. A null region clears the one declared.
  const changes = {
    ...(terms.retention !== provider.retention
      ? { retention: terms.retention }
      : {}),
    ...(terms.training !== provider.training
      ? { training: terms.training }
      : {}),
    ...(terms.region !== savedRegion ? { region: terms.region } : {}),
  }
  const hasChanges = Object.keys(changes).length > 0
  const blockedByPolicy =
    !isPolicyLoading && getAIDataPolicyViolation(policy, terms) !== null

  return (
    <SettingsCard
      title={t('Data terms')}
      description={t(
        "What your contract with this provider says about the data it is sent. Its models inherit these terms, and the project's AI data policy is checked against them.",
      )}
      footer={
        <>
          <UpdateButton
            canWrite={canWrite}
            disabled={!hasChanges || isPending}
            onClick={() => update(changes, t('Data terms updated'))}
          />
          {blockedByPolicy ? (
            <span className="flex items-center gap-1.5 text-[12px] text-muted-foreground">
              <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
              {t(
                "The project's AI data policy blocks a provider with these terms.",
              )}
            </span>
          ) : null}
        </>
      }
    >
      <DataTermsFields
        value={terms}
        onChange={setTerms}
        disabled={!canWrite || isPending}
        idPrefix="gateway-provider-settings"
        className="max-w-2xl"
      />
    </SettingsCard>
  )
}
