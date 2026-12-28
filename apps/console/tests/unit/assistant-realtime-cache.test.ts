import { afterEach, expect, test } from 'bun:test'
import { QueryClient, QueryObserver } from '@tanstack/react-query'
import type {
  AgentMessage,
  AgentMessageList,
} from '../../src/lib/appwrite/agent/models'
import { applyAssistantRealtimePayload } from '../../src/lib/assistant/realtime-cache'

const client = new QueryClient()
const conversationId = 'chat'
const messages = ['agent', 'messages', conversationId, 50]
const stats = ['agent', 'conversation-resource-stats', conversationId, 50]
const other = ['agent', 'messages', 'another-chat', 50]
const first: AgentMessage = {
  $id: 'first',
  $createdAt: '2026-01-02T00:00:00.000Z',
  $updatedAt: '2026-01-02T00:00:00.000Z',
  conversationId,
  parentMessageId: '',
  role: 'assistant',
  status: 'processing',
  runId: 'run',
  contentType: 'text',
  contentText: 'Hello',
  contextTeamId: '',
  contextProjectId: '',
  contextOrganizationId: '',
  contextPagePath: '',
  contextPageTitle: '',
  contextPageUrl: '',
  attachments: [],
  tools: [],
  routeAgent: '',
  routeNext: '',
  routeReason: '',
  timeline: [],
  editedFromMessageId: '',
  retryFromMessageId: '',
  errorCode: '',
  errorMessage: '',
  score: 0,
}

function receive(payload: unknown) {
  return applyAssistantRealtimePayload(
    client,
    ['agent.messages.update'],
    payload,
  )
}

afterEach(() => client.clear())

test('an undated insert leaves the cached page intact and refreshes only its conversation', () => {
  const page = { messages: [first], total: 3 }
  client.setQueryData(messages, page)
  client.setQueryData(stats, page)
  client.setQueryData(other, { messages: [], total: 0 })

  expect(receive({ $id: 'second', conversationId })).toBe(true)

  for (const key of [messages, stats]) {
    expect(client.getQueryData<AgentMessageList>(key)).toBe(page)
    expect(client.getQueryState(key)?.isInvalidated).toBe(true)
  }
  expect(client.getQueryState(other)?.isInvalidated).toBe(false)
})

test('repeated chunks share the active refetch until the complete message arrives', async () => {
  const page = { messages: [first], total: 1 }
  const chunk = { $id: 'second', conversationId }
  const result = { messages: [first, { ...first, ...chunk }], total: 2 }
  client.setQueryData(messages, page)
  const pending = Promise.withResolvers<AgentMessageList>()
  let requests = 0
  const observer = new QueryObserver(client, {
    queryKey: messages,
    staleTime: Infinity,
    queryFn: () => {
      requests++
      return pending.promise
    },
  })
  const refreshed = Promise.withResolvers<void>()
  const unsubscribe = observer.subscribe(({ data }) => {
    if (data?.total === result.total) refreshed.resolve()
  })
  try {
    receive(chunk)
    receive({ ...chunk, contentText: 'Hello' })
    expect(requests).toBe(1)
    expect(client.getQueryData<AgentMessageList>(messages)).toBe(page)

    pending.resolve(result)
    await refreshed.promise
    expect(client.getQueryData<AgentMessageList>(messages)).toEqual(result)
    expect(client.getQueryState(messages)?.isInvalidated).toBe(false)
  } finally {
    unsubscribe()
  }
})

test('the first event cannot seed an empty page with a malformed message', () => {
  const empty = { messages: [], total: 0 }
  for (const $createdAt of [undefined, null, 123, '', '1', 'not-a-date']) {
    client.setQueryData(messages, empty)
    receive({ ...first, $createdAt })
    expect(client.getQueryData<AgentMessageList>(messages)).toEqual(empty)
    expect(client.getQueryState(messages)?.isInvalidated).toBe(true)
  }
})

test('an undated stream patch keeps the date and tools on pages containing the message', () => {
  const tool = {
    $id: 'tool',
    $createdAt: first.$createdAt,
    $updatedAt: first.$updatedAt,
    conversationId,
    messageId: first.$id,
    runId: 'run',
    toolCallId: 'call',
    name: 'list',
    agent: 'assistant',
    status: 'completed',
    argumentsJson: '{}',
    resultText: '',
    resultJson: '{}',
    errorMessage: '',
  }
  const hydrated = { ...first, tools: [tool] }
  client.setQueryData(messages, { messages: [hydrated], total: 3 })
  client.setQueryData(stats, { messages: [], total: 0 })

  receive({
    $id: first.$id,
    conversationId,
    contentText: 'Hello world',
    tools: [],
    timelineJson: '[{"type":"status"}]',
  })

  expect(client.getQueryData<AgentMessageList>(messages)).toEqual({
    messages: [
      expect.objectContaining({
        ...hydrated,
        contentText: 'Hello world',
        timeline: [{ type: 'status' }],
      }),
    ],
    total: 3,
  })
  expect(client.getQueryState(messages)?.isInvalidated).toBe(false)
  expect(client.getQueryData<AgentMessageList>(stats)).toEqual({
    messages: [],
    total: 0,
  })
  expect(client.getQueryState(stats)?.isInvalidated).toBe(true)
})

test('a dated but incomplete snapshot cannot displace an original message', () => {
  const page = { messages: [first], total: 1 }
  client.setQueryData(messages, page)
  receive({
    $id: 'edit',
    conversationId,
    $createdAt: first.$createdAt,
    editedFromMessageId: first.$id,
  })
  expect(client.getQueryData<AgentMessageList>(messages)).toEqual(page)
  expect(client.getQueryState(messages)?.isInvalidated).toBe(true)
})

test('a malformed timestamp cannot overwrite an existing creation date', () => {
  const page = { messages: [first], total: 1 }
  client.setQueryData(messages, page)
  receive({ $id: first.$id, conversationId, $createdAt: 123 })
  expect(client.getQueryData<AgentMessageList>(messages)).toEqual(page)
})

test('a full event is inserted in chronological order and counted only once', () => {
  const earlier = {
    ...first,
    $id: 'earlier',
    $createdAt: '2026-01-01T00:00:00.000+00:00',
  }
  client.setQueryData(messages, { messages: [first], total: 3 })
  receive(earlier)
  receive(earlier)
  expect(client.getQueryData<AgentMessageList>(messages)).toEqual({
    messages: [earlier, first],
    total: 4,
  })
  expect(client.getQueryState(messages)?.isInvalidated).toBe(false)
})

test('a complete edit replaces the original without increasing the total', () => {
  const edit = { ...first, $id: 'edited', editedFromMessageId: first.$id }
  client.setQueryData(messages, { messages: [first], total: 4 })
  receive(edit)
  expect(client.getQueryData<AgentMessageList>(messages)).toEqual({
    messages: [edit],
    total: 4,
  })
})
