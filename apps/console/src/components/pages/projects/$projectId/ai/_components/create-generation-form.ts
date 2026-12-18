/**
 * What the create generation drawer holds while it is filled in, and how that
 * becomes the request of the type that is picked. A field left empty is a
 * param that is not sent, so the API uses its default.
 */

import {
  AIImageQuality,
  AISpeechFormat,
  AITextToolChoice,
  AIVideoAspectRatio,
  AIVideoResolution,
} from '@appwrite.io/console'
import {
  AI_MEDIA_MODEL_SUGGESTIONS,
  AI_PARAM_LIMITS,
  type AIGenerationType,
  type AIMethodParams,
} from '@/lib/ai/generations'
import {
  buildMessages,
  buildTools,
  createMessageDraft,
  createPartDraft,
  type MessageDraft,
  type ToolDraft,
} from '@/lib/ai/message-drafts'
import { parseNumberParam, type AIParamError } from '@/lib/ai/param-validation'
import {
  buildTextParams,
  getInitialTextParamValues,
  getTextParamText,
  type AITextParamKey,
  type AITextParamValues,
} from '@/lib/ai/text-params'

/** What the drawer opens with, such as the model a provider's page links with. */
export type CreateGenerationInitial = {
  type?: AIGenerationType
  /** As `<providerId>/<model>`. */
  model?: string
  /** The provider to take the first model of, when no model is named. */
  providerId?: string
}

/** An image in Storage, sent to the model with the message. */
export type AttachedImage = {
  bucketId: string
  fileId: string
  name: string
  mimeType: string
}

export type CreateGenerationFormState = {
  type: AIGenerationType
  /** The model of each type, so switching the type keeps what was typed. */
  models: Record<AIGenerationType, string>
  /** Run in the background. A video always does, whatever this holds. */
  async: boolean
  /** Storage bucket the file of an image, speech or video is saved to. */
  bucketId: string

  // Text
  /** One message as text, or every message the API takes, one by one. */
  messageMode: 'simple' | 'advanced'
  system: string
  message: string
  image: AttachedImage | null
  /** The messages of the advanced mode. */
  messages: MessageDraft[]
  tools: ToolDraft[]
  stream: boolean
  /** The optional params, by name. `safetyIdentifier` is every type's. */
  textParams: AITextParamValues

  // Image and video
  prompt: string

  // Image
  size: string
  quality: AIImageQuality

  // Speech
  text: string
  voice: string
  format: AISpeechFormat
  instructions: string
  speed: string

  // Video
  seconds: string
  resolution: AIVideoResolution
  aspectRatio: AIVideoAspectRatio
}

/**
 * What the selects of the media types start on: the model's own default, or
 * the API's. Left there, the param is not sent.
 */
const MEDIA_DEFAULTS = {
  quality: AIImageQuality.Auto,
  resolution: AIVideoResolution.P720,
  aspectRatio: AIVideoAspectRatio.Landscape,
} as const

/** The value of a select, or nothing when it is still on its default. */
const changed = <T extends string>(value: T, initial: T) =>
  value === initial ? undefined : value

export function getInitialFormState(
  initial: CreateGenerationInitial = {},
): CreateGenerationFormState {
  const type = initial.type ?? 'text'
  const models: Record<AIGenerationType, string> = {
    // The first text model comes from the providers, once they are listed.
    text: '',
    image: AI_MEDIA_MODEL_SUGGESTIONS.image[0] ?? '',
    speech: AI_MEDIA_MODEL_SUGGESTIONS.speech[0] ?? '',
    video: AI_MEDIA_MODEL_SUGGESTIONS.video[0] ?? '',
  }
  if (initial.model) models[type] = initial.model

  return {
    type,
    models,
    async: false,
    bucketId: '',
    messageMode: 'simple',
    system: '',
    message: '',
    image: null,
    messages: [createMessageDraft()],
    tools: [],
    stream: true,
    textParams: getInitialTextParamValues(),
    prompt: '',
    size: '',
    quality: MEDIA_DEFAULTS.quality,
    text: '',
    voice: '',
    format: AISpeechFormat.Mp3,
    instructions: '',
    speed: '',
    seconds: '',
    resolution: MEDIA_DEFAULTS.resolution,
    aspectRatio: MEDIA_DEFAULTS.aspectRatio,
  }
}

/** A stream takes no `async` and no `maxRepairs`, so either one rules it out. */
export function getStreamBlocker(
  state: CreateGenerationFormState,
): 'async' | 'maxRepairs' | null {
  if (state.async) return 'async'
  if (Number(getTextParamText(state.textParams, 'maxRepairs')) > 0) {
    return 'maxRepairs'
  }
  return null
}

/** Whether the answer is streamed: the switch is on and nothing rules it out. */
export function isStreamed(state: CreateGenerationFormState): boolean {
  return state.type === 'text' && state.stream && !getStreamBlocker(state)
}

/** Whether every param the API requires of the picked type is filled in. */
export function isFormComplete(state: CreateGenerationFormState): boolean {
  if (state.models[state.type].trim() === '') return false
  switch (state.type) {
    case 'text':
      return state.messageMode === 'simple'
        ? state.message.trim() !== ''
        : state.messages.length > 0
    case 'image':
    case 'video':
      return state.prompt.trim() !== '' && state.bucketId !== ''
    case 'speech':
      return (
        state.text.trim() !== '' &&
        state.voice.trim() !== '' &&
        state.bucketId !== ''
      )
  }
}

export type CreateGenerationRequest =
  | {
      type: 'text'
      stream: true
      params: AIMethodParams<'createTextGenerationStream'>
    }
  | {
      type: 'text'
      stream: false
      params: AIMethodParams<'createTextGeneration'>
    }
  | { type: 'image'; params: AIMethodParams<'createImageGeneration'> }
  | { type: 'speech'; params: AIMethodParams<'createSpeechGeneration'> }
  | { type: 'video'; params: AIMethodParams<'createVideoGeneration'> }

/** The fields a request can be refused for before it is sent. */
export type CreateGenerationField =
  | AITextParamKey
  | 'messages'
  | 'speed'
  | 'seconds'
export type CreateGenerationErrors = Partial<
  Record<CreateGenerationField, AIParamError>
>

/** The key the image of the simple mode is read under. */
export const SIMPLE_IMAGE_KEY = 'simple'

/**
 * The messages of the simple mode as the advanced mode holds them, to go on
 * from there.
 */
export function getMessageDrafts(
  state: CreateGenerationFormState,
): MessageDraft[] {
  const drafts: MessageDraft[] = []
  if (state.system.trim() !== '') {
    drafts.push(createMessageDraft('system', state.system))
  }
  const user = createMessageDraft('user', state.message)
  if (state.image) {
    user.parts = [{ ...createPartDraft('image'), storage: state.image }]
  }
  drafts.push(user)
  return drafts
}

/** Whether the advanced messages hold nothing that was typed. */
export function areMessageDraftsEmpty(drafts: MessageDraft[]): boolean {
  return drafts.every(
    (draft) =>
      draft.content.trim() === '' &&
      draft.parts.length === 0 &&
      draft.toolCalls.length === 0 &&
      draft.toolCallId.trim() === '',
  )
}

/** The images from Storage the messages hold, to read before sending, by key. */
export function getStorageImages(
  state: CreateGenerationFormState,
): { key: string; image: AttachedImage }[] {
  if (state.messageMode === 'simple') {
    return state.image ? [{ key: SIMPLE_IMAGE_KEY, image: state.image }] : []
  }
  return state.messages.flatMap((message) =>
    message.role === 'user'
      ? message.parts.flatMap((part) =>
          part.storage ? [{ key: part.key, image: part.storage }] : [],
        )
      : [],
  )
}

function buildSimpleMessages(
  state: CreateGenerationFormState,
  imageUrl: string | null,
): object[] {
  const messages: object[] = []
  if (state.system.trim() !== '') {
    messages.push({ role: 'system', content: state.system })
  }
  messages.push({
    role: 'user',
    content: imageUrl
      ? [
          { type: 'text', text: state.message },
          { type: 'image', url: imageUrl },
        ]
      : state.message,
  })
  return messages
}

/**
 * The request of the picked type, or the fields that can't be sent as they
 * are. `imageUrls` are the images from Storage as `data:` URLs, by key
 * (`getStorageImages`), once they are read.
 */
export function buildCreateGenerationRequest(
  state: CreateGenerationFormState,
  imageUrls?: Record<string, string>,
):
  | { request: CreateGenerationRequest; errors?: undefined }
  | { request?: undefined; errors: CreateGenerationErrors } {
  const model = state.models[state.type].trim()
  const safetyIdentifier =
    getTextParamText(state.textParams, 'safetyIdentifier').trim() || undefined

  if (state.type === 'text') {
    const built = buildTextParams(state.textParams)
    const errors: CreateGenerationErrors = { ...built.errors }
    let messages: object[] = []
    if (state.messageMode === 'simple') {
      messages = buildSimpleMessages(
        state,
        imageUrls?.[SIMPLE_IMAGE_KEY] ?? null,
      )
    } else {
      const advanced = buildMessages(state.messages, imageUrls)
      if (advanced.error) errors.messages = advanced.error
      else messages = advanced.messages
    }
    const tools = buildTools(state.tools)
    if (tools.error) errors.tools = tools.error
    if (Object.keys(errors).length > 0 || tools.error) return { errors }
    const params = {
      ...built.params,
      ...(tools.tools.length > 0 ? { tools: tools.tools } : {}),
      // The tool the model must call makes the choice "required".
      ...(tools.requiredTool
        ? {
            toolChoice: AITextToolChoice.Required,
            toolName: tools.requiredTool,
          }
        : {}),
    }
    if (isStreamed(state)) {
      const { maxRepairs: _maxRepairs, ...streamParams } = params
      return {
        request: {
          type: 'text',
          stream: true,
          params: { model, messages, ...streamParams },
        },
      }
    }
    return {
      request: {
        type: 'text',
        stream: false,
        params: {
          model,
          messages,
          ...params,
          ...(state.async ? { async: true } : {}),
        },
      },
    }
  }

  const media = { model, bucketId: state.bucketId, safetyIdentifier }

  if (state.type === 'image') {
    return {
      request: {
        type: 'image',
        params: {
          ...media,
          prompt: state.prompt,
          size: state.size.trim() || undefined,
          quality: changed(state.quality, MEDIA_DEFAULTS.quality),
          ...(state.async ? { async: true } : {}),
        },
      },
    }
  }

  if (state.type === 'speech') {
    const speed = parseNumberParam(state.speed, AI_PARAM_LIMITS.speed)
    if (speed.error) return { errors: { speed: speed.error } }
    return {
      request: {
        type: 'speech',
        params: {
          ...media,
          text: state.text,
          voice: state.voice.trim(),
          format: state.format,
          instructions: state.instructions.trim() || undefined,
          speed: speed.value,
          ...(state.async ? { async: true } : {}),
        },
      },
    }
  }

  const seconds = parseNumberParam(state.seconds, {
    ...AI_PARAM_LIMITS.seconds,
    integer: true,
  })
  if (seconds.error) return { errors: { seconds: seconds.error } }
  return {
    request: {
      type: 'video',
      params: {
        ...media,
        prompt: state.prompt,
        seconds: seconds.value,
        resolution: changed(state.resolution, MEDIA_DEFAULTS.resolution),
        aspectRatio: changed(state.aspectRatio, MEDIA_DEFAULTS.aspectRatio),
      },
    },
  }
}
