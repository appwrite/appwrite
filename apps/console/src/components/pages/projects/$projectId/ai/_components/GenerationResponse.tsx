import type { ReactNode } from 'react'
import { AppwriteException } from '@appwrite.io/console'
import { Loader2 } from 'lucide-react'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { StreamingMarkdown } from '@/components/global/shared/StreamingMarkdown'
import { Button } from '@/components/ui/button'
import {
  formatGenerationDuration,
  getGenerationFile,
  getGenerationUsage,
  type AIGeneration,
} from '@/lib/ai/generations'
import { useAIGeneration } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { stringifyJsonForDisplay } from '@/lib/json-display'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  GenerationCost,
  GenerationStatusBadge,
  GenerationUsage,
} from './GenerationCells'
import { GenerationFile } from './GenerationFile'
import { GenerationErrorLink } from './GenerationErrorLink'
import { GenerationErrorAlert, GenerationNote } from './GenerationNotices'

/** What the drawer shows below the form once "Create" is pressed. */
export type CreateGenerationResult =
  /** Sent, and nothing is back yet. */
  | { kind: 'pending' }
  /** The answer so far, while the model writes it. */
  | { kind: 'streaming'; content: string; reasoning: boolean }
  /** A stream the user stopped, with what arrived before. */
  | { kind: 'stopped'; content: string }
  /** What the API returned. `streamedContent` is the answer a stream sent. */
  | { kind: 'generation'; generation: AIGeneration; streamedContent?: string }
  /** `model` is the one that was asked for. */
  | { kind: 'error'; error: unknown; model: string }

function Waiting({ children }: { children: string }) {
  return (
    <div className="flex items-center gap-2 text-[13px] text-muted-foreground">
      <Loader2 className="h-4 w-4 shrink-0 animate-spin" />
      {children}
    </div>
  )
}

function Answer({ content }: { content: string }) {
  return (
    <div className="rounded-lg border border-border bg-background p-4">
      <StreamingMarkdown content={content} />
    </div>
  )
}

/** The generation the API returned: what it made, then how it went. */
function GenerationResult({
  projectId,
  generation: returned,
  streamedContent,
  onOpenGeneration,
}: {
  projectId: string
  generation: AIGeneration
  streamedContent?: string
  onOpenGeneration: (generationId: string) => void
}) {
  const t = useT()
  // As it is now: an `async` one finishes in the background, and realtime
  // (or polling, while it is processing) updates the cache it was put in.
  const { data } = useAIGeneration(projectId, returned.$id)
  const generation = data ?? returned
  const file = getGenerationFile(generation)
  // The API keeps the answer of a generation that isn't `async` only in its
  // response: read again, it has none, so the returned answer stays.
  const returnedContent = returned.type === 'text' ? returned.content : ''
  const content =
    generation.type === 'text'
      ? generation.content || returnedContent || streamedContent
      : ''
  const finishReason =
    generation.type === 'text' ? generation.finishReason : null

  let output: ReactNode
  if (generation.error) {
    output = <GenerationErrorAlert type={generation.error} />
  } else if (generation.status === 'processing') {
    output = (
      <GenerationNote>
        {t(
          'The generation runs in the background. Open its details to see how it ends.',
        )}
      </GenerationNote>
    )
  } else if (generation.type === 'text') {
    const hasToolCalls = generation.toolCalls.length > 0
    output = (
      <>
        {generation.json ? (
          <CodeBlock
            code={stringifyJsonForDisplay(generation.json, 2)}
            language="json"
            wrapLines
          />
        ) : content ? (
          <Answer content={content} />
        ) : hasToolCalls ? null : (
          <p className="text-[13px] text-muted-foreground">
            {t('The model returned no content.')}
          </p>
        )}
        {hasToolCalls ? (
          <CodeBlock
            code={stringifyJsonForDisplay(generation.toolCalls, 2)}
            language="json"
            label={t('Tool calls')}
            wrapLines
          />
        ) : null}
      </>
    )
  } else if (file) {
    output = (
      <GenerationFile
        projectId={projectId}
        bucketId={file.bucketId}
        fileId={file.fileId}
      />
    )
  } else {
    output = (
      <p className="text-[13px] text-muted-foreground">
        {t('This generation saved no file.')}
      </p>
    )
  }

  return (
    <>
      {output}
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[12px] text-muted-foreground">
        <GenerationStatusBadge status={generation.status} />
        {finishReason ? (
          <span>
            {t('Finish reason')}{' '}
            <code className="font-mono text-foreground">{finishReason}</code>
          </span>
        ) : null}
        {getGenerationUsage(generation) ? (
          <span className="font-mono">
            <GenerationUsage generation={generation} />
          </span>
        ) : null}
        {generation.cost != null ? (
          <span className="font-mono text-foreground">
            <GenerationCost generation={generation} />
          </span>
        ) : null}
        {generation.duration > 0 ? (
          <span className="font-mono">
            {formatGenerationDuration(generation.duration)}
          </span>
        ) : null}
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="ms-auto h-8 text-[13px]"
          onClick={() => onOpenGeneration(generation.$id)}
        >
          {t('View details')}
        </Button>
      </div>
    </>
  )
}

/** The response of the create generation drawer, below its form. */
export function GenerationResponse({
  projectId,
  result,
  onStop,
  onOpenGeneration,
}: {
  projectId: string
  result: CreateGenerationResult
  /** Closes the stream. The model still finishes. */
  onStop: () => void
  onOpenGeneration: (generationId: string) => void
}) {
  const t = useT()

  let body: ReactNode
  if (result.kind === 'pending') {
    body = <Waiting>{t('Waiting for the model...')}</Waiting>
  } else if (result.kind === 'streaming') {
    body = result.content ? (
      <Answer content={result.content} />
    ) : (
      <Waiting>
        {result.reasoning
          ? t('The model is reasoning...')
          : t('Waiting for the model...')}
      </Waiting>
    )
  } else if (result.kind === 'stopped') {
    body = (
      <>
        {result.content ? <Answer content={result.content} /> : null}
        <GenerationNote>
          {t(
            'Stopped. The model still finishes, and the generation is logged as canceled.',
          )}
        </GenerationNote>
      </>
    )
  } else if (result.kind === 'error') {
    const type =
      result.error instanceof AppwriteException ? result.error.type : null
    body = (
      <GenerationErrorAlert type={type} message={getErrorMessage(result.error)}>
        <GenerationErrorLink
          projectId={projectId}
          error={type}
          model={result.model}
        />
      </GenerationErrorAlert>
    )
  } else {
    body = (
      <GenerationResult
        projectId={projectId}
        generation={result.generation}
        streamedContent={result.streamedContent}
        onOpenGeneration={onOpenGeneration}
      />
    )
  }

  return (
    <div className="flex-shrink-0 overflow-hidden border-t border-border bg-muted/30">
      <div className="flex h-12 items-center justify-between gap-2 border-b border-border px-6">
        <span className="text-[13px] font-medium">{t('Response')}</span>
        {result.kind === 'streaming' ? (
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-8 text-[13px]"
            onClick={onStop}
          >
            {t('Stop')}
          </Button>
        ) : null}
      </div>
      <div className="max-h-[min(45dvh,420px)] space-y-3 overflow-y-auto px-6 py-4">
        {body}
      </div>
    </div>
  )
}
