import { expect, test } from 'bun:test'
import { QueryClient } from '@tanstack/react-query'
import type { AIGeneration } from '../../src/lib/ai/generations'
import { aiKeys } from '../../src/lib/react-query/hooks/ai'
import { handleAIGenerationRealtimeEvents } from '../../src/lib/realtime/ai-generation-cache'

const projectId = 'project'
const prefix = aiKeys.generations(projectId)
const firstPage = [...prefix, 0, 25, undefined, '$createdAt', 'desc']
const secondPage = [...prefix, 1, 25, undefined, '$createdAt', 'desc']
const filtered = [
  ...prefix,
  0,
  25,
  ['{"method":"equal"}'],
  '$createdAt',
  'desc',
]

const generation = (id: string, status: string) =>
  ({
    $id: id,
    type: 'text',
    status,
    model: 'appwrite/mock-chat',
  }) as unknown as AIGeneration

type Page = { total: number; generations: AIGeneration[] }

function setUp() {
  const client = new QueryClient()
  const old = generation('old', 'completed')
  for (const key of [firstPage, secondPage, filtered]) {
    client.setQueryData(key, { total: 1, generations: [old] })
  }
  return client
}

const ids = (client: QueryClient, key: unknown[]) =>
  client.getQueryData<Page>(key)?.generations.map((item) => item.$id)

test('a created generation goes on top of the newest-first first page only', () => {
  const client = setUp()
  const created = generation('new', 'processing')
  handleAIGenerationRealtimeEvents(
    client,
    projectId,
    ['generations.new.create', 'generations.*.create'],
    created as unknown as Record<string, unknown>,
  )
  expect(ids(client, firstPage)).toEqual(['new', 'old'])
  expect(client.getQueryData<Page>(firstPage)?.total).toBe(2)
  expect(ids(client, secondPage)).toEqual(['old'])
  expect(ids(client, filtered)).toEqual(['old'])
  expect(
    client.getQueryData<unknown>(aiKeys.generation(projectId, 'new')),
  ).toEqual(created)
})

test('an update replaces the row, and a late processing event never undoes a finish', () => {
  const client = setUp()
  const send = (status: string, action: string) =>
    handleAIGenerationRealtimeEvents(
      client,
      projectId,
      [`generations.new.${action}`],
      generation('new', status) as unknown as Record<string, unknown>,
    )
  send('processing', 'create')
  send('completed', 'update')
  send('processing', 'create')
  const status = (key: readonly unknown[]) =>
    String(client.getQueryData<{ status: string }>(key)?.status)
  expect(
    String(client.getQueryData<Page>(firstPage)?.generations[0]?.status),
  ).toBe('completed')
  expect(status(aiKeys.generation(projectId, 'new'))).toBe('completed')
  expect(client.getQueryData<Page>(firstPage)?.total).toBe(2)
})

test('a deleted generation leaves its pages and its details', () => {
  const client = setUp()
  client.setQueryData(
    aiKeys.generation(projectId, 'old'),
    generation('old', 'completed'),
  )
  handleAIGenerationRealtimeEvents(
    client,
    projectId,
    ['generations.old.delete'],
    null,
  )
  expect(ids(client, firstPage)).toEqual([])
  expect(client.getQueryData<Page>(firstPage)?.total).toBe(0)
  expect(ids(client, filtered)).toEqual([])
  expect(
    client.getQueryData(aiKeys.generation(projectId, 'old')),
  ).toBeUndefined()
})

test('a payload that is not the generation is ignored', () => {
  const client = setUp()
  handleAIGenerationRealtimeEvents(
    client,
    projectId,
    ['generations.new.create'],
    { $id: 'something-else' },
  )
  expect(ids(client, firstPage)).toEqual(['old'])
})
