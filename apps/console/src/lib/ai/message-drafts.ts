/**
 * The advanced messages and the tools of the create generation drawer, as it
 * holds them while they are filled in, and how they become the `messages` and
 * `tools` of `createTextGeneration`. Shapes follow the API's own reader of
 * them: a message has a `role` and a `content` (a string or a list of parts),
 * an `assistant` message can carry `toolCalls`, and a `tool` message answers
 * one of them by its `toolCallId`. A tool has a `name`, a `description` and
 * its `parameters` as a JSON Schema of type `object`.
 */

import {
  parseJsonObjectParam,
  type AIParamError,
} from '@/lib/ai/param-validation'

export const AI_MESSAGE_ROLES = ['system', 'user', 'assistant', 'tool'] as const
export type AIMessageRole = (typeof AI_MESSAGE_ROLES)[number]

/** The parts a user message can carry besides its text. */
export const AI_MESSAGE_PART_TYPES = [
  'image',
  'file',
  'audio',
  'video',
] as const
export type AIMessagePartType = (typeof AI_MESSAGE_PART_TYPES)[number]

/** An image in Storage, read into a `data:` URL when the request is sent. */
export type StorageImage = {
  bucketId: string
  fileId: string
  name: string
  mimeType: string
}

export type MessagePartDraft = {
  key: string
  type: AIMessagePartType
  /** An HTTPS URL, or a `data:` URL. Empty while `storage` names the image. */
  url: string
  /** A file's name, sent with a file part only. */
  name: string
  /** An image picked from Storage instead of a URL. */
  storage: StorageImage | null
}

export type ToolCallDraft = {
  key: string
  id: string
  name: string
  /** A JSON object, as text. */
  arguments: string
}

export type MessageDraft = {
  key: string
  role: AIMessageRole
  content: string
  /** User messages. */
  parts: MessagePartDraft[]
  /** Assistant messages. */
  toolCalls: ToolCallDraft[]
  /** Tool messages: the tool call this answers. */
  toolCallId: string
}

export type ToolDraft = {
  key: string
  name: string
  description: string
  /** A JSON Schema of type object, as text. Empty: the tool takes none. */
  parameters: string
  /** The model must call this tool (`toolChoice: required` + `toolName`). */
  required: boolean
}

let lastKey = 0
/** A key for React lists, never sent. */
export const draftKey = () => `draft-${++lastKey}`

export function createMessageDraft(
  role: AIMessageRole = 'user',
  content = '',
): MessageDraft {
  return {
    key: draftKey(),
    role,
    content,
    parts: [],
    toolCalls: [],
    toolCallId: '',
  }
}

export function createPartDraft(
  type: AIMessagePartType = 'image',
): MessagePartDraft {
  return { key: draftKey(), type, url: '', name: '', storage: null }
}

export function createToolCallDraft(): ToolCallDraft {
  return { key: draftKey(), id: '', name: '', arguments: '{}' }
}

export function createToolDraft(): ToolDraft {
  return {
    key: draftKey(),
    name: '',
    description: '',
    parameters: '',
    required: false,
  }
}

/** The role a message added after `previous` most likely has. */
export function nextRole(previous: MessageDraft | undefined): AIMessageRole {
  if (!previous || previous.role === 'system') return 'user'
  if (previous.role === 'assistant' && previous.toolCalls.length > 0) {
    return 'tool'
  }
  return previous.role === 'user' ? 'assistant' : 'user'
}

/** The tool call IDs of the assistant messages before `index`, for a tool message to answer. */
export function toolCallIdsBefore(
  messages: MessageDraft[],
  index: number,
): string[] {
  return messages
    .slice(0, index)
    .flatMap((message) =>
      message.role === 'assistant'
        ? message.toolCalls.map((call) => call.id.trim()).filter(Boolean)
        : [],
    )
}

/** Why the messages or the tools can't be sent: English copy with `{placeholders}`. */
export type DraftError = AIParamError

const at = (index: number) => String(index + 1)

/**
 * The `messages` the drafts make, or why they can't be sent. `imageUrls` holds
 * the `data:` URL of each image picked from Storage, by its part's key; left
 * out while they are not read yet, the drafts are only checked. Checks only
 * what the form can tell; the API says what else is wrong.
 */
export function buildMessages(
  drafts: MessageDraft[],
  imageUrls?: Record<string, string>,
): { messages: object[]; error?: undefined } | { error: DraftError } {
  if (drafts.length === 0) {
    return { error: { message: 'Add at least one message.' } }
  }
  const messages: object[] = []
  for (const [index, draft] of drafts.entries()) {
    if (draft.role === 'tool') {
      if (draft.toolCallId.trim() === '') {
        return {
          error: {
            message:
              'Message {index} needs the ID of the tool call it answers.',
            replacements: { index: at(index) },
          },
        }
      }
      messages.push({
        role: 'tool',
        toolCallId: draft.toolCallId.trim(),
        content: draft.content,
      })
      continue
    }

    const parts: object[] = []
    if (draft.role === 'user') {
      for (const part of draft.parts) {
        const url = part.storage
          ? (imageUrls?.[part.key] ?? (imageUrls ? '' : 'data:'))
          : part.url.trim()
        if (!url) {
          return {
            error: {
              message: 'Message {index} has an attachment without a URL.',
              replacements: { index: at(index) },
            },
          }
        }
        parts.push({
          type: part.type,
          url,
          ...(part.type === 'file' && part.name.trim()
            ? { name: part.name.trim() }
            : {}),
        })
      }
    }

    const toolCalls: object[] = []
    if (draft.role === 'assistant') {
      for (const call of draft.toolCalls) {
        if (call.id.trim() === '' || call.name.trim() === '') {
          return {
            error: {
              message:
                'Message {index} has a tool call without an ID or a name.',
              replacements: { index: at(index) },
            },
          }
        }
        const args = parseJsonObjectParam(call.arguments)
        if (args.error) {
          return {
            error: {
              message:
                'Message {index} has a tool call whose arguments are not a JSON object.',
              replacements: { index: at(index) },
            },
          }
        }
        toolCalls.push({
          id: call.id.trim(),
          name: call.name.trim(),
          arguments: args.value ?? {},
        })
      }
    }

    const hasText = draft.content.trim() !== ''
    if (!hasText && parts.length === 0 && toolCalls.length === 0) {
      return {
        error: {
          message: 'Message {index} is empty.',
          replacements: { index: at(index) },
        },
      }
    }

    messages.push({
      role: draft.role,
      ...(parts.length > 0
        ? {
            content: [
              ...(hasText ? [{ type: 'text', text: draft.content }] : []),
              ...parts,
            ],
          }
        : hasText || toolCalls.length === 0
          ? { content: draft.content }
          : {}),
      ...(toolCalls.length > 0 ? { toolCalls } : {}),
    })
  }
  return { messages }
}

const AI_TOOL_NAME_MAX_LENGTH = 64

function isToolNameStart(char: string): boolean {
  return (
    (char >= 'a' && char <= 'z') || (char >= 'A' && char <= 'Z') || char === '_'
  )
}

/**
 * Whether every provider takes the name, as the API checks it: up to 64
 * letters, digits, `_` and `-`, starting with a letter or `_`.
 */
export function isValidToolName(name: string): boolean {
  if (name.length === 0 || name.length > AI_TOOL_NAME_MAX_LENGTH) return false
  if (!isToolNameStart(name[0])) return false
  for (const char of name.slice(1)) {
    const valid =
      isToolNameStart(char) || (char >= '0' && char <= '9') || char === '-'
    if (!valid) return false
  }
  return true
}

/**
 * The `tools` the drafts make, with the one the model must call, or why they
 * can't be sent.
 */
export function buildTools(
  drafts: ToolDraft[],
):
  | { tools: object[]; requiredTool?: string; error?: undefined }
  | { error: DraftError } {
  const tools: object[] = []
  const names = new Set<string>()
  let requiredTool: string | undefined
  for (const [index, draft] of drafts.entries()) {
    const name = draft.name.trim()
    if (!isValidToolName(name)) {
      return {
        error: {
          message:
            "Tool {index} needs a name: a letter or '_', then up to 63 letters, digits, '_' or '-'.",
          replacements: { index: at(index) },
        },
      }
    }
    if (names.has(name)) {
      return {
        error: {
          message: 'Tool {index} repeats the name {name}.',
          replacements: { index: at(index), name },
        },
      }
    }
    names.add(name)
    const parameters = parseJsonObjectParam(draft.parameters)
    if (
      parameters.error ||
      (parameters.value && parameters.value.type !== 'object')
    ) {
      return {
        error: {
          message:
            'Tool {index} needs its parameters as a JSON Schema of type object.',
          replacements: { index: at(index) },
        },
      }
    }
    if (draft.required) requiredTool = name
    tools.push({
      name,
      description: draft.description.trim(),
      ...(parameters.value ? { parameters: parameters.value } : {}),
    })
  }
  return { tools, requiredTool }
}
