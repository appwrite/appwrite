import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { SERVER_SDK_OPTIONS } from '@/components/pages/projects/$projectId/shared/connect-sdks'
import { AI_CONNECT_API_KEY_PLACEHOLDER } from '@/lib/ai/connect-snippets'
import {
  AI_TEXT_GENERATION_OPTIONAL_PARAMS,
  AI_TEXT_GENERATION_STREAM_OPTIONAL_PARAMS,
  getAITextGenerationSamples,
  getAITextGenerationSnippets,
  getAITextGenerationStreamSnippets,
} from '@/lib/ai/sdk-snippets'

const ctx = {
  endpoint: 'https://fra.cloud.appwrite.io/v1',
  projectId: 'project-1',
  // An OpenRouter model: its ID has slashes of its own.
  model: 'openrouter/anthropic/claude-sonnet-5.5',
}

const snippets = getAITextGenerationSnippets(ctx)

describe('AI SDK samples of a model', () => {
  test('one per server SDK the AI service is generated for', () => {
    expect(snippets.map((snippet) => snippet.id)).toEqual([
      'node',
      'python',
      'php',
      'ruby',
      'go',
      'dart',
      'dotnet',
      'kotlin',
      'java',
      'swift',
      'rust',
    ])
    const known = new Set(SERVER_SDK_OPTIONS.map((option) => option.id))
    for (const snippet of snippets) expect(known.has(snippet.id)).toBe(true)
  })

  test('each sets up the client, the AI service, and calls the model', () => {
    for (const { id, code } of snippets) {
      expect(code, id).toContain(ctx.endpoint)
      expect(code, id).toContain(ctx.projectId)
      expect(code, id).toContain(AI_CONNECT_API_KEY_PLACEHOLDER)
      expect(code, id).toContain(ctx.model)
      expect(code, id).toMatch(/\bAi\b|ai\.New/)
      expect(code, id).toMatch(
        /create_?[Tt]ext_?[Gg]eneration|CreateTextGeneration/,
      )
      expect(code, id).toContain('Hello!')
      expect(code, id).not.toContain('\u2014')
    }
  })

  test('quotes stay valid for a model with a quote in its name', () => {
    const [node] = getAITextGenerationSnippets({ ...ctx, model: "it's/m" })
    expect(node.code).toContain("model: 'it\\'s/m'")
  })

  test('Rust passes None for every optional parameter, in order', () => {
    // The positional overload of the generated SDK, in the same order.
    const types = readFileSync(
      'node_modules/@appwrite.io/console/types/services/ai.d.ts',
      'utf8',
    )
    const signature = types.match(
      /createTextGeneration\(model: string, ([^)]*)\)/,
    )
    expect(signature).not.toBeNull()
    const optional = signature![1]
      .split(', ')
      .slice(1)
      .map((param) => param.split('?:')[0])
      .map((name) => name.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`))
    expect<string[]>([...AI_TEXT_GENERATION_OPTIONAL_PARAMS]).toEqual(optional)

    const rust = snippets.find((snippet) => snippet.id === 'rust')!.code
    expect(rust.match(/None, \/\//g)).toHaveLength(optional.length)
  })
})

describe('AI SDK streaming samples', () => {
  const streams = getAITextGenerationStreamSnippets(ctx)

  test('one per SDK, in the order of the other samples', () => {
    expect(streams.map((snippet) => snippet.id)).toEqual(
      snippets.map((snippet) => snippet.id),
    )
    expect(
      getAITextGenerationSamples(ctx).map(({ id, streaming, nonStreaming }) => [
        id,
        streaming.id,
        nonStreaming.id,
      ]),
    ).toEqual(snippets.map(({ id }) => [id, id, id]))
  })

  test('each streams the model and prints the text of each delta', () => {
    for (const { id, code } of streams) {
      expect(code, id).toContain(ctx.endpoint)
      expect(code, id).toContain(ctx.projectId)
      expect(code, id).toContain(AI_CONNECT_API_KEY_PLACEHOLDER)
      expect(code, id).toContain(ctx.model)
      expect(code, id).toMatch(
        /create_?[Tt]ext_?[Gg]eneration_?[Ss]tream|CreateTextGenerationStream/,
      )
      expect(code, id).toMatch(/['"]delta['"]/)
      expect(code, id).not.toContain('\u2014')
    }
  })

  test('Rust passes None for every optional parameter of the stream, in order', () => {
    const types = readFileSync(
      'node_modules/@appwrite.io/console/types/services/ai.d.ts',
      'utf8',
    )
    const signature = types.match(
      /createTextGenerationStream\(model: string, ([^)]*)\)/,
    )
    expect(signature).not.toBeNull()
    const optional = signature![1]
      .split(', ')
      .slice(1)
      .map((param) => param.split('?:')[0])
      .map((name) => name.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`))
    expect<string[]>([...AI_TEXT_GENERATION_STREAM_OPTIONAL_PARAMS]).toEqual(
      optional,
    )

    const rust = streams.find((snippet) => snippet.id === 'rust')!.code
    expect(rust.match(/None, \/\//g)).toHaveLength(optional.length)
  })
})
