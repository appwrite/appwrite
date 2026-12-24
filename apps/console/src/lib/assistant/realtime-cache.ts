import type { QueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import type * as AgentModels from '@/lib/appwrite/agent/models'
import { isAssistantMessageInFlight, normalizeTimeline } from './turn-view'

type MessagesCache = AgentModels.AgentMessageList

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object'
}

// An event may introduce a message or patch a cached one. Check only incoming
// fields on a patch so streaming text doesn't require re-parsing hydrated tools.
const messageSchema = z.looseObject({
  $id: z.string().min(1),
  $createdAt: z.iso.datetime({ offset: true }),
  $updatedAt: z.string(),
  conversationId: z.string().min(1),
  parentMessageId: z.string(),
  role: z.string(),
  status: z.string(),
  runId: z.string(),
  contentType: z.string(),
  contentText: z.string(),
  contextTeamId: z.string(),
  contextProjectId: z.string(),
  contextOrganizationId: z.string(),
  contextPagePath: z.string(),
  contextPageTitle: z.string(),
  contextPageUrl: z.string(),
  attachments: z.array(z.string()),
  tools: z.array(
    z.looseObject({
      $id: z.string(),
      $createdAt: z.string(),
      $updatedAt: z.string(),
      conversationId: z.string(),
      messageId: z.string(),
      runId: z.string(),
      toolCallId: z.string(),
      name: z.string(),
      agent: z.string(),
      status: z.string(),
      argumentsJson: z.string(),
      resultText: z.string(),
      resultJson: z.string(),
      errorMessage: z.string(),
    }),
  ),
  routeAgent: z.string(),
  routeNext: z.string(),
  routeReason: z.string(),
  timeline: z.array(z.record(z.string(), z.unknown())),
  editedFromMessageId: z.string(),
  retryFromMessageId: z.string(),
  errorCode: z.string(),
  errorMessage: z.string(),
  score: z.number(),
}) satisfies z.ZodType<AgentModels.AgentMessage>

const messagePatchSchema = messageSchema.partial().required({
  $id: true,
  conversationId: true,
})

function asAssistantTool(
  payload: Record<string, unknown>,
): AgentModels.AgentTool | null {
  if (typeof payload.$id !== 'string') return null
  if (typeof payload.messageId !== 'string') return null
  return payload as unknown as AgentModels.AgentTool
}

function asAssistantConversation(
  payload: Record<string, unknown>,
): AgentModels.AgentConversation | null {
  if (typeof payload.$id !== 'string') return null
  return payload as unknown as AgentModels.AgentConversation
}

function upsertMessageInList(
  messages: AgentModels.AgentMessage[],
  patch: z.infer<typeof messagePatchSchema>,
): AgentModels.AgentMessage[] | undefined {
  const index = messages.findIndex((entry) => entry.$id === patch.$id)
  const previous = messages[index]
  const next = previous
    ? {
        ...previous,
        ...patch,
        $createdAt: patch.$createdAt ?? previous.$createdAt,
        // A stream may omit tools or send an empty list before hydration.
        tools: patch.tools?.length ? patch.tools : previous.tools,
      }
    : messageSchema.safeParse({ tools: [], timeline: [], ...patch }).data
  if (!next) return

  let nextMessages = [...messages]
  if (index < 0) nextMessages.push(next)
  else nextMessages[index] = next

  // Drop a superseded original only after validating its replacement.
  if (next.editedFromMessageId) {
    nextMessages = nextMessages.filter(
      (message) => message.$id !== next.editedFromMessageId,
    )
  }

  return nextMessages.sort((a, b) => a.$createdAt.localeCompare(b.$createdAt))
}

function upsertToolOnMessage(
  message: AgentModels.AgentMessage,
  tool: AgentModels.AgentTool,
): AgentModels.AgentMessage {
  const tools = Array.isArray(message.tools) ? [...message.tools] : []
  const existingIndex = tools.findIndex(
    (entry) =>
      entry.$id === tool.$id ||
      (!!tool.toolCallId && entry.toolCallId === tool.toolCallId),
  )
  if (existingIndex >= 0) {
    tools[existingIndex] = { ...tools[existingIndex], ...tool }
  } else {
    tools.push(tool)
  }
  return { ...message, tools }
}

function sortConversationsByUpdatedAt(
  conversations: AgentModels.AgentConversation[],
): AgentModels.AgentConversation[] {
  return [...conversations].sort((a, b) =>
    (b.$updatedAt ?? '').localeCompare(a.$updatedAt ?? ''),
  )
}

function conversationsEqualForList(
  previous: AgentModels.AgentConversation,
  next: AgentModels.AgentConversation,
): boolean {
  return (
    previous.status === next.status &&
    previous.lockState === next.lockState &&
    previous.title === next.title &&
    previous.$updatedAt === next.$updatedAt &&
    previous.activeMessageId === next.activeMessageId
  )
}

function isAutomationRunConversation(conversation: {
  automationId?: string | null
}): boolean {
  return Boolean(
    typeof conversation.automationId === 'string' &&
      conversation.automationId.trim(),
  )
}

export function mergeAssistantConversationIntoCache(
  queryClient: QueryClient,
  conversation: AgentModels.AgentConversation,
): void {
  queryClient.setQueriesData<AgentModels.AgentConversation[] | undefined>(
    { queryKey: ['agent', 'conversations'], exact: false },
    (old) => {
      if (!old) return old
      const index = old.findIndex((entry) => entry.$id === conversation.$id)
      // Agents list must not include automation runs.
      if (isAutomationRunConversation(conversation)) {
        if (index < 0) return old
        const next = old.filter((entry) => entry.$id !== conversation.$id)
        return next.length === old.length ? old : next
      }
      if (index >= 0) {
        const merged = { ...old[index], ...conversation }
        if (conversationsEqualForList(old[index], merged)) {
          return old
        }
        const next = [...old]
        next[index] = merged
        // Only re-sort when updatedAt moved; status-only patches keep order stable.
        if (old[index].$updatedAt === merged.$updatedAt) {
          return next
        }
        return sortConversationsByUpdatedAt(next)
      }
      return sortConversationsByUpdatedAt([conversation, ...old])
    },
  )

  // Re-hydrate list-row resource counters when a run finishes (tools may only
  // be complete on the terminal conversation/message payloads).
  const status = conversation.status?.toLowerCase() ?? ''
  if (
    status === 'ready' ||
    status === 'completed' ||
    status === 'failed' ||
    status === 'error' ||
    status === 'stopped' ||
    status === 'cancelled' ||
    status === 'canceled'
  ) {
    void queryClient.invalidateQueries({
      queryKey: ['agent', 'conversation-resource-stats', conversation.$id],
      exact: false,
    })
  }
}

/** Patch a conversation row (e.g. status) without requiring a full payload. */
export function patchAssistantConversationInCache(
  queryClient: QueryClient,
  conversationId: string,
  patch: Partial<AgentModels.AgentConversation>,
): void {
  queryClient.setQueriesData<AgentModels.AgentConversation[] | undefined>(
    { queryKey: ['agent', 'conversations'], exact: false },
    (old) => {
      if (!old) return old
      const index = old.findIndex((entry) => entry.$id === conversationId)
      if (index < 0) return old
      const merged = { ...old[index], ...patch }
      if (conversationsEqualForList(old[index], merged)) {
        return old
      }
      const next = [...old]
      next[index] = merged
      if (
        patch.$updatedAt !== undefined &&
        old[index].$updatedAt !== merged.$updatedAt
      ) {
        return sortConversationsByUpdatedAt(next)
      }
      return next
    },
  )
}

function syncConversationStatusFromMessage(
  queryClient: QueryClient,
  message: Pick<AgentModels.AgentMessage, 'conversationId' | 'role' | 'status'>,
): void {
  if (message.role !== 'assistant') return

  const status = message.status?.toLowerCase() ?? ''
  if (!status) return

  // Status-only — do not bump $updatedAt from message streams (re-sorts/flicker).
  if (isAssistantMessageInFlight(message.status)) {
    patchAssistantConversationInCache(queryClient, message.conversationId, {
      status: status === 'queued' ? 'queued' : 'running',
    })
    return
  }

  if (status === 'failed' || status === 'error') {
    patchAssistantConversationInCache(queryClient, message.conversationId, {
      status: 'failed',
    })
    return
  }

  if (status === 'stopped' || status === 'cancelled' || status === 'canceled') {
    patchAssistantConversationInCache(queryClient, message.conversationId, {
      status: 'stopped',
    })
  }

  // Terminal "ready/completed" is left to conversation realtime payloads so we
  // do not clear an in-flight conversation from a single message completion.
}

export function removeAssistantConversationFromCache(
  queryClient: QueryClient,
  conversationId: string,
): void {
  queryClient.setQueriesData<AgentModels.AgentConversation[] | undefined>(
    { queryKey: ['agent', 'conversations'], exact: false },
    (old) => old?.filter((entry) => entry.$id !== conversationId),
  )
  queryClient.removeQueries({
    queryKey: ['agent', 'messages', conversationId],
  })
  queryClient.removeQueries({
    queryKey: ['agent', 'conversation-resource-stats', conversationId],
  })
}

const messageQueries = ['messages', 'conversation-resource-stats'] as const

export function mergeAssistantMessageIntoCache(
  queryClient: QueryClient,
  message: { $id: string; conversationId: string } & Record<string, unknown>,
): void {
  const timeline = message.timeline ?? message.timelineJson
  const patch = messagePatchSchema.safeParse({
    ...message,
    ...(timeline !== undefined
      ? { timeline: normalizeTimeline(timeline) }
      : {}),
  }).data

  // Each page can contain a different set of messages and hydrated tools.
  for (const resource of messageQueries) {
    const pages = queryClient.getQueriesData<MessagesCache>({
      queryKey: ['agent', resource, message.conversationId],
    })
    for (const [queryKey, page] of pages) {
      const old = page ?? { messages: [], total: 0 }
      const messages = patch && upsertMessageInList(old.messages, patch)
      if (!messages) {
        // Leave the page untouched. Repeated chunks must not cancel an in-flight fetch.
        void queryClient.invalidateQueries(
          { queryKey, exact: true },
          { cancelRefetch: false },
        )
        continue
      }

      const added = messages.length - old.messages.length
      queryClient.setQueryData<MessagesCache>(queryKey, {
        messages,
        total: Math.max(old.total + added, messages.length),
      })
    }
  }
}

export function mergeAssistantToolIntoCache(
  queryClient: QueryClient,
  tool: AgentModels.AgentTool,
): void {
  const update = (old: MessagesCache | undefined) => {
    if (!old?.messages?.length) return old
    let changed = false
    const messages = old.messages.map((message) => {
      if (message.$id !== tool.messageId) return message
      changed = true
      return upsertToolOnMessage(message, tool)
    })
    return changed ? { ...old, messages } : old
  }
  for (const resource of messageQueries) {
    // Without a conversation id, scan all message caches for this message id.
    const queryKey = tool.conversationId
      ? ['agent', resource, tool.conversationId]
      : ['agent', resource]
    queryClient.setQueriesData<MessagesCache>({ queryKey }, update)
  }
}

/** Match both `agent.messages` / `agentmessages` and legacy `assistant.*` forms. */
function eventMatchesAssistantResource(
  eventNames: string[],
  resource: 'conversations' | 'messages' | 'tools' | 'mcps',
): boolean {
  const patterns = [
    `agent${resource}`,
    `agent.${resource}`,
    `assistant${resource}`,
    `assistant.${resource}`,
  ]
  return eventNames.some((event) =>
    patterns.some((pattern) => event.includes(pattern)),
  )
}

export function applyAssistantRealtimePayload(
  queryClient: QueryClient,
  events: string[],
  payload: unknown,
): boolean {
  if (!isRecord(payload)) return false

  const eventNames = events.map((event) => event.toLowerCase())
  const isDelete = eventNames.some((event) => event.includes('.delete'))

  if (eventMatchesAssistantResource(eventNames, 'conversations')) {
    if (isDelete && typeof payload.$id === 'string') {
      removeAssistantConversationFromCache(queryClient, payload.$id)
      void queryClient.invalidateQueries({
        queryKey: ['agent', 'automations'],
        exact: false,
      })
      return true
    }
    const conversation = asAssistantConversation(payload)
    if (conversation) {
      mergeAssistantConversationIntoCache(queryClient, conversation)
      // Keep automation run lists in sync (conversations keyed by automationId).
      void queryClient.invalidateQueries({
        queryKey: ['agent', 'automations'],
        exact: false,
      })
      return true
    }
  }

  if (eventMatchesAssistantResource(eventNames, 'messages')) {
    const { $id, conversationId, role, status } = payload
    if (typeof $id === 'string' && typeof conversationId === 'string') {
      mergeAssistantMessageIntoCache(queryClient, {
        ...payload,
        $id,
        conversationId,
      })
      // A status event can arrive before the conversation list refreshes.
      if (typeof role === 'string' && typeof status === 'string') {
        syncConversationStatusFromMessage(queryClient, {
          conversationId,
          role,
          status,
        })
      }
      return true
    }
  }

  if (eventMatchesAssistantResource(eventNames, 'tools')) {
    const tool = asAssistantTool(payload)
    if (tool) {
      mergeAssistantToolIntoCache(queryClient, tool)
      return true
    }
  }

  if (eventMatchesAssistantResource(eventNames, 'mcps')) {
    queryClient.invalidateQueries({ queryKey: ['agent', 'mcps'] })
    return true
  }

  return false
}
