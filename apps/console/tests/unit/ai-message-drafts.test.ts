import { expect, test } from 'bun:test'
import {
  buildMessages,
  buildTools,
  createMessageDraft,
  createPartDraft,
  createToolCallDraft,
  createToolDraft,
  isValidToolName,
  nextRole,
  toolCallIdsBefore,
} from '../../src/lib/ai/message-drafts'

test('a conversation with a tool call and its result becomes the messages the API takes', () => {
  const system = createMessageDraft('system', 'Be brief.')
  const user = createMessageDraft('user', 'What is in the picture?')
  user.parts = [
    { ...createPartDraft('image'), url: 'https://example.com/cat.png' },
    {
      ...createPartDraft('file'),
      url: 'data:application/pdf;base64,AA',
      name: 'a.pdf',
    },
  ]
  const assistant = createMessageDraft('assistant')
  assistant.toolCalls = [
    {
      ...createToolCallDraft(),
      id: 'call_1',
      name: 'getWeather',
      arguments: '{"city":"Prague"}',
    },
  ]
  const tool = createMessageDraft('tool', '{"temperature":3}')
  tool.toolCallId = 'call_1'

  expect(buildMessages([system, user, assistant, tool])).toEqual({
    messages: [
      { role: 'system', content: 'Be brief.' },
      {
        role: 'user',
        content: [
          { type: 'text', text: 'What is in the picture?' },
          { type: 'image', url: 'https://example.com/cat.png' },
          {
            type: 'file',
            url: 'data:application/pdf;base64,AA',
            name: 'a.pdf',
          },
        ],
      },
      {
        role: 'assistant',
        toolCalls: [
          { id: 'call_1', name: 'getWeather', arguments: { city: 'Prague' } },
        ],
      },
      { role: 'tool', toolCallId: 'call_1', content: '{"temperature":3}' },
    ],
  })
  expect(toolCallIdsBefore([system, user, assistant, tool], 3)).toEqual([
    'call_1',
  ])
  expect(nextRole(assistant)).toBe('tool')
  expect(nextRole(user)).toBe('assistant')
})

test('an image from Storage is checked first, then sent as the data URL read for it', () => {
  const user = createMessageDraft('user', 'Look')
  const part = {
    ...createPartDraft('image'),
    storage: {
      bucketId: 'b',
      fileId: 'f',
      name: 'cat.png',
      mimeType: 'image/png',
    },
  }
  user.parts = [part]
  expect(buildMessages([user]).error).toBeUndefined()
  expect(
    buildMessages([user], { [part.key]: 'data:image/png;base64,AA' }),
  ).toEqual({
    messages: [
      {
        role: 'user',
        content: [
          { type: 'text', text: 'Look' },
          { type: 'image', url: 'data:image/png;base64,AA' },
        ],
      },
    ],
  })
})

test('messages that cannot be sent say which one and why', () => {
  const tool = createMessageDraft('tool', 'result')
  expect(buildMessages([tool]).error?.message).toContain('ID of the tool call')
  expect(
    buildMessages([createMessageDraft('user')]).error?.replacements,
  ).toEqual({ index: '1' })
  expect(buildMessages([]).error?.message).toBe('Add at least one message.')
})

test('tools take a valid unique name and object parameters, and one can be required', () => {
  const weather = {
    ...createToolDraft(),
    name: 'getWeather',
    description: 'Weather.',
    required: true,
  }
  const search = {
    ...createToolDraft(),
    name: 'search',
    parameters: '{"type":"object","properties":{"q":{"type":"string"}}}',
  }
  expect(buildTools([weather, search])).toEqual({
    tools: [
      { name: 'getWeather', description: 'Weather.' },
      {
        name: 'search',
        description: '',
        parameters: { type: 'object', properties: { q: { type: 'string' } } },
      },
    ],
    requiredTool: 'getWeather',
  })
  expect(buildTools([{ ...weather, name: '1bad' }]).error).toBeDefined()
  expect(
    buildTools([weather, { ...search, name: 'getWeather' }]).error
      ?.replacements,
  ).toEqual({
    index: '2',
    name: 'getWeather',
  })
  expect(
    buildTools([{ ...search, parameters: '{"type":"string"}' }]).error,
  ).toBeDefined()
})

test('tool names are those every provider takes', () => {
  for (const name of [
    'getWeather',
    '_private',
    'search-docs',
    'a',
    'x'.repeat(64),
  ]) {
    expect(isValidToolName(name)).toBe(true)
  }
  for (const name of [
    '',
    '1bad',
    '-dash',
    'has space',
    'dot.name',
    'ü',
    'x'.repeat(65),
  ]) {
    expect(isValidToolName(name)).toBe(false)
  }
})
