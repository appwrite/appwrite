/**
 * Fullscreen wizard that adds a Gateway provider.
 * Step 1: pick the type of provider.
 * Step 2: its name, ID and API key. "Create" saves it.
 * Step 3: the provider exists. Test the connection and limit its models.
 */

import { useEffect, useState } from 'react'
import { useNavigate, useParams } from '@tanstack/react-router'
import { ID } from '@appwrite.io/console'
import { toast } from 'sonner'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { analyticsAttrs } from '@/lib/analytics-actions'
import type {
  GatewayProvider,
  GatewayProviderCreateType,
} from '@/lib/appwrite/gateway'
import { getGatewayProviderTypeInfo } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import {
  useCreateGatewayProvider,
  useGatewayProviders,
  useUpdateGatewayProvider,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useProjectSupportsAI } from '../../../shared/AIPlanGate'
import { AllowedModelsInput } from '../../_components/AllowedModelsInput'
import { getCreateGenerationSearch } from '../../_components/CreateGenerationButton'
import { DEFAULT_DATA_TERMS } from '../../_components/DataTermsFields'
import { DisabledTooltip } from '../../_components/DisabledTooltip'
import {
  getProviderTypeName,
  useGatewayAccess,
} from '../../_components/use-gateway-access'
import {
  ConfigureProviderForm,
  getProviderIdError,
  isValidProviderId,
  type ConfigureProviderValues,
} from './_components/ConfigureProviderForm'
import { ConnectionTest } from './_components/ConnectionTest'
import { ProviderPicker } from './_components/ProviderPicker'

type Step = 'pick' | 'configure' | 'models'

const FORM_ID = 'create-gateway-provider-form'

/** Above the fullscreen wizard, as its popovers and selects are. */
const WIZARD_TOOLTIP_CLASS = 'z-[10070]'

/** A provider that was just created allows every model. */
const NO_MODELS: string[] = []

const EMPTY_VALUES: ConfigureProviderValues = {
  name: '',
  providerId: undefined,
  endpoint: '',
  apiKey: '',
  terms: DEFAULT_DATA_TERMS,
}

/**
 * The type's own ID reads best in front of a model, as in `openai/<model>`.
 * A project that has it already gets the next free one.
 */
function suggestProviderId(type: string, existingIds: string[]): string {
  if (!existingIds.includes(type)) return type
  let suffix = 2
  while (existingIds.includes(`${type}-${suffix}`)) suffix += 1
  return `${type}-${suffix}`
}

export function CreateProviderWizardView() {
  const t = useT()
  const { projectId } = useParams({ strict: false })
  const pid = projectId as string
  const navigate = useNavigate()

  const { supportsAI, isLoading: planLoading } = useProjectSupportsAI(pid)
  const { features, canWriteProviders, canCreateGenerations } =
    useGatewayAccess(pid)
  const { providers } = useGatewayProviders(supportsAI ? pid : null)

  const [step, setStep] = useState<Step>('pick')
  const [type, setType] = useState<GatewayProviderCreateType | null>(null)
  const [values, setValues] = useState<ConfigureProviderValues>(EMPTY_VALUES)
  const [created, setCreated] = useState<GatewayProvider | null>(null)
  const [models, setModels] = useState<string[]>(NO_MODELS)

  const createMutation = useCreateGatewayProvider(pid)
  const updateMutation = useUpdateGatewayProvider(pid)

  // The API refuses providers on a plan without AI. The Gateway page says so.
  useEffect(() => {
    if (planLoading || supportsAI) return
    void navigate({
      to: '/projects/$projectId/gateway',
      params: { projectId: pid },
      replace: true,
    })
  }, [planLoading, supportsAI, navigate, pid])

  const typeName = type ? getProviderTypeName(type, t) : ''
  const providerIdError =
    step === 'configure'
      ? getProviderIdError(
          values.providerId,
          providers.map((provider) => provider.$id),
          t,
        )
      : null

  const canSubmit =
    type !== null &&
    canWriteProviders &&
    !createMutation.isPending &&
    values.name.trim().length > 0 &&
    values.apiKey.trim().length > 0 &&
    (type !== 'custom' || values.endpoint.trim().length > 0) &&
    isValidProviderId(values.providerId) &&
    providerIdError === null

  const handlePick = (nextType: GatewayProviderCreateType) => {
    setType(nextType)
    setValues({
      ...EMPTY_VALUES,
      name: getProviderTypeName(nextType, t),
      providerId: suggestProviderId(
        nextType,
        providers.map((provider) => provider.$id),
      ),
    })
    createMutation.reset()
    setStep('configure')
  }

  const handleCreate = () => {
    if (!type || !canSubmit) return
    // `enabled` and `models` keep the API's defaults: the provider starts
    // enabled and allows every model. The next step limits its models.
    createMutation.mutate(
      {
        type,
        providerId: values.providerId || ID.unique(),
        name: values.name.trim(),
        apiKey: values.apiKey.trim(),
        ...(type === 'custom' ? { endpoint: values.endpoint.trim() } : {}),
        retention: values.terms.retention,
        training: values.terms.training,
        ...(values.terms.region ? { region: values.terms.region } : {}),
      },
      {
        onSuccess: (provider) => {
          toast.success(t('Provider created'))
          setCreated(provider)
          setModels(NO_MODELS)
          setStep('models')
        },
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Could not create provider'))),
      },
    )
  }

  /** Saves the allowed models, when any were added, then leaves the wizard. */
  const handleFinish = (destination: 'provider' | 'generation') => {
    if (!created || !type) return
    const leave = () => {
      if (destination === 'generation') {
        void navigate({
          to: '/projects/$projectId/ai',
          params: { projectId: pid },
          search: getCreateGenerationSearch({ provider: created.$id }),
        })
        return
      }
      void navigate({
        to: '/projects/$projectId/gateway/providers/$providerId',
        params: { projectId: pid, providerId: created.$id },
      })
    }

    if (models.length === 0) {
      leave()
      return
    }
    updateMutation.mutate(
      { type, providerId: created.$id, models },
      {
        onSuccess: leave,
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update allowed models')),
          ),
      },
    )
  }

  const title =
    step === 'models'
      ? t('Test and allow models')
      : step === 'configure' && type
        ? t('Add {name} provider').replace('{name}', typeName)
        : t('Add provider')

  const footer =
    step === 'configure' && type ? (
      <div className="flex w-full justify-end">
        <DisabledTooltip
          contentClassName={WIZARD_TOOLTIP_CLASS}
          tooltip={
            canWriteProviders
              ? undefined
              : t("You don't have permission to add providers.")
          }
        >
          <Button type="submit" form={FORM_ID} disabled={!canSubmit}>
            {t('Create')}
          </Button>
        </DisabledTooltip>
      </div>
    ) : step === 'models' && created ? (
      <div className="flex w-full flex-wrap justify-end gap-2">
        {features.ai ? (
          <DisabledTooltip
            contentClassName={WIZARD_TOOLTIP_CLASS}
            tooltip={
              canCreateGenerations
                ? undefined
                : t("You don't have permission to create generations.")
            }
          >
            <Button
              type="button"
              variant="outline"
              disabled={!canCreateGenerations || updateMutation.isPending}
              onClick={() => handleFinish('generation')}
              {...analyticsAttrs('create-generation')}
            >
              <AI_PRODUCT_ICON className="me-1.5 h-4 w-4" />
              {t('Create generation')}
            </Button>
          </DisabledTooltip>
        ) : null}
        <Button
          type="button"
          disabled={updateMutation.isPending}
          onClick={() => handleFinish('provider')}
        >
          {t('Done')}
        </Button>
      </div>
    ) : undefined

  return (
    <WizardLayout
      title={title}
      fullscreen
      useSidebar={false}
      maxWidth={step === 'pick' ? 'max-w-4xl' : 'max-w-2xl'}
      fallbackPath={`/projects/${pid}/gateway`}
      showBackButton={step === 'configure'}
      onBack={() => setStep('pick')}
      footer={footer}
      footerAlign="right"
      initialFocusKey={step}
    >
      {step === 'pick' ? <ProviderPicker onPick={handlePick} /> : null}

      {step === 'configure' && type ? (
        <ConfigureProviderForm
          formId={FORM_ID}
          type={type}
          values={values}
          onChange={setValues}
          onSubmit={handleCreate}
          providerIdError={providerIdError}
          error={createMutation.error}
          disabled={createMutation.isPending}
        />
      ) : null}

      {step === 'models' && created && type ? (
        <div className="w-full space-y-6">
          <p className="text-[13px] text-muted-foreground">
            {t(
              'The provider is created and ready to use. Limit its models here, or later in its settings.',
            )}
          </p>
          <ConnectionTest
            projectId={pid}
            providerId={created.$id}
            type={type}
          />
          <div className="space-y-2">
            <Label htmlFor="gateway-provider-models">
              {t('Allowed models')}
            </Label>
            <AllowedModelsInput
              id="gateway-provider-models"
              projectId={pid}
              providerId={created.$id}
              value={models}
              onChange={setModels}
              savedValue={NO_MODELS}
              exampleModel={getGatewayProviderTypeInfo(type).exampleModel}
              disabled={updateMutation.isPending}
            />
          </div>
        </div>
      ) : null}
    </WizardLayout>
  )
}
