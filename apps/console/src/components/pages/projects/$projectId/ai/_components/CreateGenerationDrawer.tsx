import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { AITextToolChoice } from '@appwrite.io/console'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { Button } from '@/components/ui/button'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { sdk } from '@/lib/appwrite/sdk'
import {
  AI_GENERATION_TYPE_ICONS,
  AI_GENERATION_TYPE_LABELS,
  AI_GENERATION_TYPES,
  type AIGeneration,
  type AIGenerationType,
} from '@/lib/ai/generations'
import type { ToolDraft } from '@/lib/ai/message-drafts'
import { readStorageImageAsDataUrl } from '@/lib/ai/message-image'
import { formatParamError } from '@/lib/ai/param-validation'
import type { AITextParamKey, AITextParamValue } from '@/lib/ai/text-params'
import { readTextGenerationStream } from '@/lib/ai/text-stream'
import { splitModel } from '@/lib/ai/providers'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  aiKeys,
  mergeAIGenerationIntoCache,
  useAIModel,
} from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { AdvancedParams } from './AdvancedParams'
import {
  buildCreateGenerationRequest,
  getInitialFormState,
  getStorageImages,
  isFormComplete,
  isStreamed,
  type CreateGenerationErrors,
  type CreateGenerationFormState,
  type CreateGenerationInitial,
  type CreateGenerationRequest,
} from './create-generation-form'
import {
  GenerationResponse,
  type CreateGenerationResult,
} from './GenerationResponse'
import {
  ImageGenerationFields,
  SpeechGenerationFields,
  VideoGenerationFields,
} from './MediaGenerationFields'
import { ModelField } from './ModelField'
import { TextGenerationFields } from './TextGenerationFields'
import { ToolsEditor } from './ToolsEditor'
import { useAIAccess } from './use-ai-access'
import { getModelWarning, useGenerationModels } from './use-generation-models'

/** How long typing a model rests before the Console asks the API about it. */
const MODEL_LOOKUP_DELAY_MS = 400

/** How long after it answers the API has logged a generation. */
const LOG_DELAY_MS = 2000

// A streamed answer updates the response many times a second: the form
// around it renders again only when what it shows changes.
const ModelInput = memo(ModelField)
const TextFields = memo(TextGenerationFields)
const ImageFields = memo(ImageGenerationFields)
const SpeechFields = memo(SpeechGenerationFields)
const VideoFields = memo(VideoGenerationFields)
const Advanced = memo(AdvancedParams)

interface CreateGenerationDrawerProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  /** What the form starts with, such as the model a provider's page links with. */
  initial?: CreateGenerationInitial
  /** Opens the details of a generation the drawer has created. */
  onOpenGeneration: (generationId: string) => void
}

export function CreateGenerationDrawer({
  open,
  onOpenChange,
  projectId,
  initial,
  onOpenGeneration,
}: CreateGenerationDrawerProps) {
  const t = useT()
  return (
    <BaseDrawer
      open={open}
      onOpenChange={onOpenChange}
      title={t('Create generation')}
      maxWidth="sm:max-w-2xl"
      disableAutoFocus
    >
      {open ? (
        <CreateGenerationForm
          projectId={projectId}
          initial={initial}
          onOpenChange={onOpenChange}
          onOpenGeneration={onOpenGeneration}
        />
      ) : null}
    </BaseDrawer>
  )
}

/** Sends the request to the method of its type. A stream reports its text as it arrives. */
async function sendRequest(
  projectId: string,
  request: CreateGenerationRequest,
  onDelta: (content: string) => void,
  onReasoning: () => void,
  signal: AbortSignal,
) {
  const ai = sdk.forProject(projectId).ai
  switch (request.type) {
    case 'text':
      return request.stream
        ? await readTextGenerationStream(
            ai.createTextGenerationStream(request.params),
            { onDelta, onReasoning },
            signal,
          )
        : await ai.createTextGeneration(request.params)
    case 'image':
      return await ai.createImageGeneration(request.params)
    case 'speech':
      return await ai.createSpeechGeneration(request.params)
    case 'video':
      return await ai.createVideoGeneration(request.params)
  }
}

function CreateGenerationForm({
  projectId,
  initial,
  onOpenChange,
  onOpenGeneration,
}: Omit<CreateGenerationDrawerProps, 'open'>) {
  const t = useT()
  const queryClient = useQueryClient()
  const { canSeeProviders, canWriteProviders } = useAIAccess(projectId)
  // Models and their terms come from the providers: without access to them,
  // the model is typed with no suggestions and no warnings.
  const aiProjectId = canSeeProviders ? projectId : null

  const [state, setState] = useState(() => getInitialFormState(initial))
  const [advancedOpen, setAdvancedOpen] = useState(false)
  const [errors, setErrors] = useState<CreateGenerationErrors>({})
  const [result, setResult] = useState<CreateGenerationResult | null>(null)
  const [isRunning, setIsRunning] = useState(false)

  // Closing the drawer closes the stream, as pressing "Stop" does.
  const abortController = useRef<AbortController | null>(null)
  useEffect(() => () => abortController.current?.abort(), [])

  const update = useCallback((patch: Partial<CreateGenerationFormState>) => {
    setState((previous) => ({ ...previous, ...patch }))
    setErrors((previous) => {
      const cleared = (['speed', 'seconds', 'messages'] as const).filter(
        (key) => key in patch && key in previous,
      )
      if (cleared.length === 0) return previous
      const next = { ...previous }
      for (const key of cleared) delete next[key]
      return next
    })
  }, [])

  const updateParam = useCallback(
    (key: AITextParamKey, value: AITextParamValue) => {
      setState((previous) => ({
        ...previous,
        textParams: { ...previous.textParams, [key]: value },
        // A tool the model must call needs the choice "required".
        tools:
          key === 'toolChoice' && value !== AITextToolChoice.Required
            ? previous.tools.map((tool) =>
                tool.required ? { ...tool, required: false } : tool,
              )
            : previous.tools,
      }))
      setErrors((previous) => {
        if (!(key in previous)) return previous
        const next = { ...previous }
        delete next[key]
        return next
      })
    },
    [],
  )

  const updateTools = useCallback((tools: ToolDraft[]) => {
    setState((previous) => ({
      ...previous,
      tools,
      textParams: tools.some((tool) => tool.required)
        ? { ...previous.textParams, toolChoice: AITextToolChoice.Required }
        : previous.textParams,
    }))
    setErrors((previous) => {
      if (!('tools' in previous)) return previous
      const { tools: _tools, ...next } = previous
      return next
    })
  }, [])

  const updateModel = useCallback((model: string) => {
    setState((previous) => ({
      ...previous,
      models: { ...previous.models, [previous.type]: model },
    }))
  }, [])

  // The model of each type starts as the first one of that type the
  // providers list, once they have: only once per type, and never over a
  // model that is already there.
  const models = useGenerationModels(
    aiProjectId,
    state.type,
    initial?.providerId,
  )
  const { defaultModel } = models
  const settledDefaults = useRef(new Set<AIGenerationType>())
  useEffect(() => {
    const type = state.type
    if (!defaultModel || settledDefaults.current.has(type)) return
    settledDefaults.current.add(type)
    setState((previous) =>
      previous.models[type]
        ? previous
        : {
            ...previous,
            models: { ...previous.models, [type]: defaultModel },
          },
    )
  }, [defaultModel, state.type])

  // What is known about the model, once typing rests: while it changes, or
  // right after the type does, nothing is asked and nothing is warned about.
  const model = state.models[state.type]
  const trimmedModel = model.trim()
  const settledModel = useDebouncedValue(trimmedModel, MODEL_LOOKUP_DELAY_MS)
  const isSettled = settledModel === trimmedModel
  const settled = splitModel(settledModel)
  const canLookUp =
    isSettled &&
    settled.modelId !== '' &&
    models.providers.some(
      (provider) => provider.$id === settled.providerId && provider.enabled,
    )
  const listedModelQuery = useAIModel(
    canLookUp ? aiProjectId : null,
    settled.providerId,
    settled.modelId,
  )
  const listedModel = canLookUp ? listedModelQuery.data : undefined
  const warning = isSettled
    ? getModelWarning({
        type: state.type,
        model: settledModel,
        models,
        listedModel,
      })
    : null

  // Made again only when it changes, so the params around it are not drawn
  // again with each piece of a streamed answer.
  const toolsError = errors.tools ? formatParamError(errors.tools, t) : null
  const supportedParameters = listedModel?.supportedParameters
  const toolsEditor = useMemo(
    () =>
      state.type === 'text' ? (
        <ToolsEditor
          tools={state.tools}
          onChange={updateTools}
          error={toolsError}
          unsupported={
            !!supportedParameters && !supportedParameters.includes('tools')
          }
          disabled={isRunning}
        />
      ) : null,
    [
      state.type,
      state.tools,
      updateTools,
      toolsError,
      supportedParameters,
      isRunning,
    ],
  )

  const handleTypeChange = (type: AIGenerationType) => {
    update({ type })
    setErrors({})
    setResult(null)
  }

  const handleStop = () => abortController.current?.abort()

  const handleCreate = async () => {
    if (isRunning) return
    const built = buildCreateGenerationRequest(state)
    if (built.errors) {
      setErrors(built.errors)
      // The speed, the length and the messages have fields of their own:
      // the rest is under "Advanced".
      if (
        Object.keys(built.errors).some(
          (key) => key in state.textParams || key === 'tools',
        )
      ) {
        setAdvancedOpen(true)
      }
      return
    }

    const controller = new AbortController()
    abortController.current = controller
    setErrors({})
    setIsRunning(true)
    // A stream can be stopped from the start, before the model writes anything.
    setResult(
      isStreamed(state)
        ? { kind: 'streaming', content: '', reasoning: false }
        : { kind: 'pending' },
    )

    // Text arrives in small pieces: the response is drawn once a frame.
    let content = ''
    let reasoning = false
    let frame: number | null = null
    const draw = () => {
      frame = null
      setResult({ kind: 'streaming', content, reasoning })
    }
    const schedule = () => {
      frame ??= requestAnimationFrame(draw)
    }

    let created: AIGeneration | null = null
    try {
      let request = built.request
      const images = request.type === 'text' ? getStorageImages(state) : []
      if (images.length > 0) {
        const imageUrls: Record<string, string> = {}
        for (const { key, image } of images) {
          imageUrls[key] = await readStorageImageAsDataUrl(projectId, image)
        }
        request =
          buildCreateGenerationRequest(state, imageUrls).request ?? request
      }
      // Stopped while the image was read: nothing was sent.
      if (controller.signal.aborted) throw new Error('Stopped')

      const generation = (await sendRequest(
        projectId,
        request,
        (delta) => {
          content += delta
          schedule()
        },
        () => {
          reasoning = true
          schedule()
        },
        controller.signal,
      )) as AIGeneration
      // The API logs it a moment after it answers: the list and its details
      // show what was returned until then, and realtime brings what changes.
      created = generation
      mergeAIGenerationIntoCache(queryClient, projectId, generation)
      setResult({
        kind: 'generation',
        generation,
        streamedContent: content || undefined,
      })
    } catch (error) {
      setResult(
        controller.signal.aborted
          ? { kind: 'stopped', content }
          : { kind: 'error', error, model: trimmedModel },
      )
    } finally {
      if (frame !== null) cancelAnimationFrame(frame)
      if (abortController.current === controller) {
        abortController.current = null
      }
      setIsRunning(false)
      // One that failed or was stopped is logged too, without an answer to
      // show: the list is read again once it can have it.
      if (!created) {
        setTimeout(() => {
          void queryClient.invalidateQueries({
            queryKey: aiKeys.generations(projectId),
          })
        }, LOG_DELAY_MS)
      }
    }
  }

  const fieldsProps = {
    projectId,
    state,
    onChange: update,
    disabled: isRunning,
  }

  return (
    <>
      <div className="border-t border-border shrink-0" />

      <div className="flex flex-col flex-1 min-h-0">
        <div className="flex-1 overflow-y-auto min-h-0">
          <div className="px-6 py-6 space-y-5">
            <Tabs
              value={state.type}
              onValueChange={(type) =>
                handleTypeChange(type as AIGenerationType)
              }
              className="w-full"
            >
              <TabsList className="grid h-9 w-full grid-cols-4">
                {AI_GENERATION_TYPES.map((type) => {
                  const Icon = AI_GENERATION_TYPE_ICONS[type]
                  return (
                    <TabsTrigger
                      key={type}
                      value={type}
                      disabled={isRunning}
                      className="text-[13px]"
                    >
                      <Icon className="size-3.5" />
                      {t(AI_GENERATION_TYPE_LABELS[type])}
                    </TabsTrigger>
                  )
                })}
              </TabsList>
            </Tabs>

            <ModelInput
              type={state.type}
              value={model}
              onChange={updateModel}
              suggestions={models.suggestions}
              noModels={
                models.providersReady &&
                models.defaultModel === null &&
                !models.modelsFailed
              }
              modelsFailed={models.defaultModel === null && models.modelsFailed}
              addProviderProjectId={canWriteProviders ? projectId : null}
              warning={warning ? formatParamError(warning, t) : null}
              disabled={isRunning}
            />

            {state.type === 'text' ? (
              <TextFields {...fieldsProps} errors={errors} />
            ) : state.type === 'image' ? (
              <ImageFields {...fieldsProps} errors={errors} />
            ) : state.type === 'speech' ? (
              <SpeechFields {...fieldsProps} errors={errors} />
            ) : (
              <VideoFields {...fieldsProps} errors={errors} />
            )}

            <div className="border-t border-border pt-2">
              <Advanced
                type={state.type}
                open={advancedOpen}
                onOpenChange={setAdvancedOpen}
                values={state.textParams}
                onChange={updateParam}
                errors={errors}
                supportedParameters={listedModel?.supportedParameters}
                tools={toolsEditor}
                disabled={isRunning}
              />
            </div>
          </div>
        </div>

        {result ? (
          <GenerationResponse
            projectId={projectId}
            result={result}
            onStop={handleStop}
            onOpenGeneration={onOpenGeneration}
          />
        ) : null}
      </div>

      <div className="flex-shrink-0 flex items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
        <Button
          type="button"
          onClick={() => void handleCreate()}
          disabled={isRunning || !isFormComplete(state)}
        >
          {t('Create')}
        </Button>
        <Button
          type="button"
          variant="outline"
          onClick={() => onOpenChange(false)}
        >
          {t('Close')}
        </Button>
      </div>
    </>
  )
}
