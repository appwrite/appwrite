import { useMemo } from 'react'
import type {
  AIGeneration,
  AIGenerationImage,
  AIGenerationSpeech,
  AIGenerationText,
  AIGenerationVideo,
} from '@/lib/appwrite/ai'
import { GenerationsTable } from './GenerationsTable'

const NO_SELECTION = new Set<string>()
const noop = () => {}

type SampleBase = Pick<
  AIGeneration,
  | '$id'
  | '$createdAt'
  | '$updatedAt'
  | 'model'
  | 'status'
  | 'error'
  | 'async'
  | 'duration'
  | 'apiKeyId'
  | 'guardrailIds'
>

function sampleBase(
  id: string,
  model: string,
  minutesAgo: number,
  duration: number,
  overrides: Partial<SampleBase> = {},
): SampleBase {
  const createdAt = new Date(Date.now() - minutesAgo * 60 * 1000).toISOString()
  return {
    $id: id,
    $createdAt: createdAt,
    $updatedAt: createdAt,
    model,
    status: 'completed',
    error: '',
    async: false,
    duration,
    apiKeyId: '',
    guardrailIds: [],
    ...overrides,
  }
}

function sampleText(
  base: SampleBase,
  overrides: Partial<AIGenerationText> = {},
): AIGenerationText {
  return {
    ...base,
    type: 'text',
    content: '',
    reasoning: '',
    json: null,
    toolCalls: [],
    logprobs: [],
    finishReason: 'stop',
    repairs: 0,
    repairStatus: null,
    streamed: false,
    timeToFirstToken: 0.3,
    inputTokens: 42,
    outputTokens: 18,
    cacheReadTokens: 0,
    cacheWriteTokens: 0,
    reasoningTokens: 0,
    ...overrides,
  }
}

/** Sample rows for the plan gate. Nothing here comes from the API. */
function buildSampleGenerations(): AIGeneration[] {
  const image: AIGenerationImage = {
    ...sampleBase('6b4c1e0a7d3f52a9c804', 'appwrite/gpt-image-2', 14, 9.6),
    type: 'image',
    bucketId: 'generated',
    fileId: '6b4c1e0a7d3f52a9c805',
    size: '1024x1024',
    quality: 'medium',
    inputTokens: 12,
    outputTokens: 1056,
  }
  const speech: AIGenerationSpeech = {
    ...sampleBase('6b4c1d77e2b9406fa1c3', 'appwrite/gpt-4o-mini-tts', 31, 1.9),
    type: 'speech',
    bucketId: 'generated',
    fileId: '6b4c1d77e2b9406fa1c4',
    voice: 'coral',
    format: 'mp3',
    speed: 1,
    inputCharacters: 420,
    outputDuration: 28,
  }
  const video: AIGenerationVideo = {
    ...sampleBase('6b4c1c2f905e7b3d6a18', 'appwrite/sora-2', 2, 0, {
      status: 'processing',
      async: true,
    }),
    type: 'video',
    bucketId: 'generated',
    fileId: '',
    seconds: 8,
    resolution: '720p',
    aspectRatio: '16:9',
    outputDuration: null,
  }
  return [
    sampleText(
      sampleBase('6b4c1f3a2e8d90b7c651', 'appwrite/gpt-5.2', 1, 0.84),
      { streamed: true },
    ),
    video,
    image,
    sampleText(
      sampleBase('6b4c1e55c07a3f1d92e6', 'appwrite/gpt-5.2', 22, 1.42, {
        async: true,
      }),
      { inputTokens: 1240, outputTokens: 340 },
    ),
    speech,
    sampleText(
      sampleBase('6b4c1b90a4d6e83f2c07', 'appwrite/gpt-5.2', 47, 0.21, {
        status: 'failed',
        error: 'ai_provider_rate_limited',
      }),
      {
        finishReason: null,
        timeToFirstToken: null,
        inputTokens: null,
        outputTokens: null,
      },
    ),
  ]
}

/**
 * The generations list with sample rows, for behind the upgrade curtain of a
 * plan without AI. Static: nothing in it can be focused or clicked.
 */
export function GenerationsPreview({ projectId }: { projectId: string }) {
  const generations = useMemo(() => buildSampleGenerations(), [])
  return (
    <div inert aria-hidden>
      <GenerationsTable
        projectId={projectId}
        generations={generations}
        selectedGenerationIds={NO_SELECTION}
        onToggleGeneration={noop}
        onToggleAll={noop}
        activeGenerationId={null}
        onOpenGeneration={noop}
        onDeleteGeneration={noop}
        deleteDisabled
        // The upgrade curtain around the preview draws the frame.
        className="rounded-none border-0"
      />
    </div>
  )
}
