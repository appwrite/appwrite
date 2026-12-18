import { describe, expect, test } from 'bun:test'
import {
  AIGenerationStatus,
  AISpeechFormat,
  type Models,
} from '@appwrite.io/console'
import {
  formatGenerationDuration,
  getGenerationFile,
  getGenerationStatusBadge,
  getGenerationUsage,
  getModelGenerationType,
  getModelTypes,
  modelTypeQuery,
  type AIGeneration,
} from '@/lib/ai/generations'

const base = {
  $id: 'generation-1',
  $createdAt: '2026-12-16T10:00:00.000+00:00',
  $updatedAt: '2026-12-16T10:00:02.000+00:00',
  model: 'appwrite/gpt-5.2',
  status: AIGenerationStatus.Completed,
  error: '',
  async: false,
  duration: 1.42,
  apiKeyId: '',
  guardrailIds: [],
}

function text(fields: Partial<Models.AiGenerationText> = {}): AIGeneration {
  return {
    ...base,
    content: '',
    reasoning: '',
    json: null,
    toolCalls: [],
    logprobs: [],
    repairs: 0,
    streamed: false,
    ...fields,
    type: 'text',
  }
}

function image(fields: Partial<Models.AiGenerationImage> = {}): AIGeneration {
  return {
    ...base,
    model: 'appwrite/gpt-image-2',
    bucketId: 'media',
    fileId: 'image-1',
    ...fields,
    type: 'image',
  }
}

function speech(fields: Partial<Models.AiGenerationSpeech> = {}): AIGeneration {
  return {
    ...base,
    model: 'appwrite/gpt-4o-mini-tts',
    bucketId: 'media',
    fileId: 'speech-1',
    voice: 'alloy',
    format: AISpeechFormat.Mp3,
    ...fields,
    type: 'speech',
  }
}

function video(fields: Partial<Models.AiGenerationVideo> = {}): AIGeneration {
  return {
    ...base,
    model: 'appwrite/sora-2',
    async: true,
    bucketId: 'media',
    fileId: 'video-1',
    ...fields,
    type: 'video',
  }
}

describe('formatGenerationDuration', () => {
  test('shows a dash when there is no duration yet', () => {
    expect(formatGenerationDuration(null)).toBe('-')
    expect(formatGenerationDuration(undefined)).toBe('-')
    expect(formatGenerationDuration(0)).toBe('-')
    expect(formatGenerationDuration(-1)).toBe('-')
    expect(formatGenerationDuration(Number.NaN)).toBe('-')
    expect(formatGenerationDuration(Number.POSITIVE_INFINITY)).toBe('-')
  })

  test('shows less than a second in milliseconds', () => {
    expect(formatGenerationDuration(0.84)).toBe('840ms')
    expect(formatGenerationDuration(0.005)).toBe('5ms')
    expect(formatGenerationDuration(0.1234)).toBe('123ms')
  })

  test('shows less than a minute in seconds, to two decimals at most', () => {
    expect(formatGenerationDuration(1)).toBe('1s')
    expect(formatGenerationDuration(1.42)).toBe('1.42s')
    expect(formatGenerationDuration(1.4)).toBe('1.4s')
    expect(formatGenerationDuration(12.344)).toBe('12.34s')
    expect(formatGenerationDuration(59.5)).toBe('59.5s')
  })

  test('shows a minute and more in minutes and seconds', () => {
    expect(formatGenerationDuration(60)).toBe('1m')
    expect(formatGenerationDuration(125)).toBe('2m 5s')
    expect(formatGenerationDuration(125.4)).toBe('2m 5s')
    expect(formatGenerationDuration(600)).toBe('10m')
  })

  // Rounded before the unit is picked, so a value never reads `1000ms` or `60s`.
  test('carries a value that rounds up to the next unit', () => {
    expect(formatGenerationDuration(0.9996)).toBe('1s')
    expect(formatGenerationDuration(59.999)).toBe('1m')
    expect(formatGenerationDuration(119.6)).toBe('2m')
  })
})

describe('getGenerationUsage', () => {
  test('a text generation reports its tokens', () => {
    expect(
      getGenerationUsage(text({ inputTokens: 120, outputTokens: 48 })),
    ).toEqual({ kind: 'tokens', input: 120, output: 48 })
  })

  test('a missing side of the tokens counts as zero', () => {
    expect(getGenerationUsage(text({ outputTokens: 48 }))).toEqual({
      kind: 'tokens',
      input: 0,
      output: 48,
    })
    expect(
      getGenerationUsage(text({ inputTokens: 120, outputTokens: null })),
    ).toEqual({ kind: 'tokens', input: 120, output: 0 })
  })

  test('zero tokens are still a usage', () => {
    expect(
      getGenerationUsage(text({ inputTokens: 0, outputTokens: 0 })),
    ).toEqual({ kind: 'tokens', input: 0, output: 0 })
  })

  test('a text generation without tokens reports nothing', () => {
    expect(
      getGenerationUsage(text({ status: AIGenerationStatus.Processing })),
    ).toBeNull()
    expect(
      getGenerationUsage(text({ inputTokens: null, outputTokens: null })),
    ).toBeNull()
  })

  test('an image generation reports its tokens', () => {
    expect(
      getGenerationUsage(image({ inputTokens: 30, outputTokens: 4160 })),
    ).toEqual({ kind: 'tokens', input: 30, output: 4160 })
    expect(getGenerationUsage(image())).toBeNull()
  })

  test('a speech generation reports its characters before its tokens', () => {
    expect(getGenerationUsage(speech({ inputCharacters: 512 }))).toEqual({
      kind: 'characters',
      characters: 512,
    })
    expect(
      getGenerationUsage(
        speech({ inputCharacters: 512, inputTokens: 90, outputTokens: 700 }),
      ),
    ).toEqual({ kind: 'characters', characters: 512 })
  })

  test('a speech generation billed by tokens reports its tokens', () => {
    expect(
      getGenerationUsage(speech({ inputTokens: 90, outputTokens: 700 })),
    ).toEqual({ kind: 'tokens', input: 90, output: 700 })
    expect(
      getGenerationUsage(
        speech({ inputCharacters: null, inputTokens: 90, outputTokens: 700 }),
      ),
    ).toEqual({ kind: 'tokens', input: 90, output: 700 })
    expect(getGenerationUsage(speech())).toBeNull()
  })

  test('a video generation reports the seconds it made', () => {
    expect(getGenerationUsage(video({ outputDuration: 8 }))).toEqual({
      kind: 'seconds',
      seconds: 8,
    })
  })

  test('a video generation that made nothing yet reports nothing', () => {
    expect(
      getGenerationUsage(
        video({ status: AIGenerationStatus.Processing, fileId: '' }),
      ),
    ).toBeNull()
    expect(getGenerationUsage(video({ outputDuration: null }))).toBeNull()
  })
})

describe('getGenerationStatusBadge', () => {
  test('has a label and a variant for every status', () => {
    expect(getGenerationStatusBadge('completed')).toEqual({
      label: 'Completed',
      variant: 'completed',
    })
    expect(getGenerationStatusBadge('processing')).toEqual({
      label: 'Processing',
      variant: 'processing',
    })
    expect(getGenerationStatusBadge('failed')).toEqual({
      label: 'Failed',
      variant: 'failed',
    })
    expect(getGenerationStatusBadge('canceled')).toEqual({
      label: 'Canceled',
      variant: 'info',
    })
  })

  test('shows a status it does not know as it is', () => {
    expect(getGenerationStatusBadge('queued')).toEqual({
      label: 'queued',
      variant: 'outline',
    })
    expect(getGenerationStatusBadge('')).toEqual({
      label: '',
      variant: 'outline',
    })
  })
})

describe('getGenerationFile', () => {
  test('a text generation has no file', () => {
    expect(getGenerationFile(text({ content: 'Hello' }))).toBeNull()
  })

  test('a completed image, speech or video generation has its file', () => {
    expect(getGenerationFile(image())).toEqual({
      bucketId: 'media',
      fileId: 'image-1',
    })
    expect(getGenerationFile(speech())).toEqual({
      bucketId: 'media',
      fileId: 'speech-1',
    })
    expect(getGenerationFile(video())).toEqual({
      bucketId: 'media',
      fileId: 'video-1',
    })
  })

  test('a generation has no file until it has a file ID', () => {
    expect(
      getGenerationFile(
        video({ status: AIGenerationStatus.Processing, fileId: '' }),
      ),
    ).toBeNull()
    expect(
      getGenerationFile(
        image({ status: AIGenerationStatus.Failed, fileId: '' }),
      ),
    ).toBeNull()
    expect(getGenerationFile(speech({ bucketId: '' }))).toBeNull()
  })
})

describe('model types', () => {
  const listed = (types: string[]) =>
    ({ types }) as unknown as Pick<Models.AiModel, 'types'>

  test('keeps the known types, in the order of the tabs', () => {
    expect(getModelTypes(listed(['speech', 'text', 'image']))).toEqual([
      'text',
      'image',
      'speech',
    ])
    expect(getModelTypes(listed(['music']))).toEqual([])
  })

  test('starts a generation on text when the model makes it', () => {
    expect(getModelGenerationType(listed(['image', 'text']))).toBe('text')
    expect(getModelGenerationType(listed(['speech']))).toBe('speech')
    expect(getModelGenerationType(listed([]))).toBe('text')
  })

  test('lists the models of one type with contains', () => {
    expect(JSON.parse(modelTypeQuery('video'))).toEqual({
      method: 'contains',
      attribute: 'types',
      values: ['video'],
    })
  })
})
