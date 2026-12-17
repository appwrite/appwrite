import { useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { StreamingMarkdown } from '@/components/global/shared/StreamingMarkdown'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { getGenerationFile, type AIGeneration } from '@/lib/ai/generations'
import { useT } from '@/lib/i18n/translate'
import { stringifyJsonForDisplay } from '@/lib/json-display'
import { GenerationFile } from './GenerationFile'
import { GenerationErrorLink } from './GenerationErrorLink'
import { GenerationErrorAlert, GenerationNote } from './GenerationNotices'

type OutputTab = 'content' | 'reasoning' | 'json' | 'toolCalls'

function firstOutputTab(generation: Models.AiGenerationText): OutputTab {
  if (generation.content) return 'content'
  if (generation.json) return 'json'
  if (generation.toolCalls.length > 0) return 'toolCalls'
  if (generation.reasoning) return 'reasoning'
  return 'content'
}

function EmptyOutput({ children }: { children: string }) {
  return (
    <div className="rounded-lg border border-border bg-card p-3">
      <code className="text-[13px] text-muted-foreground">{children}</code>
    </div>
  )
}

/** The answer an `async` text generation kept: its text, reasoning, JSON and tool calls. */
function TextOutputTabs({
  generation,
}: {
  generation: Models.AiGenerationText
}) {
  const t = useT()
  // Opens on the tab that has something. Keyed by generation, so a refresh of
  // the same one keeps the tab that was picked.
  const [tab, setTab] = useState<OutputTab>(() => firstOutputTab(generation))

  return (
    <Tabs
      value={tab}
      onValueChange={(value) => setTab(value as OutputTab)}
      className="w-full gap-4"
    >
      <TabsList className="grid h-9 w-full grid-cols-4">
        <TabsTrigger value="content" className="text-[13px]">
          {t('Content')}
        </TabsTrigger>
        <TabsTrigger value="reasoning" className="text-[13px]">
          {t('Reasoning')}
        </TabsTrigger>
        <TabsTrigger value="json" className="text-[13px]">
          JSON
        </TabsTrigger>
        <TabsTrigger value="toolCalls" className="text-[13px]">
          {t('Tool calls')}
          {generation.toolCalls.length > 0 && (
            <span className="ms-1.5 text-muted-foreground">
              ({generation.toolCalls.length})
            </span>
          )}
        </TabsTrigger>
      </TabsList>

      <TabsContent value="content" className="mt-0">
        {generation.content ? (
          <div className="rounded-lg border border-border bg-card p-4">
            <StreamingMarkdown content={generation.content} />
          </div>
        ) : (
          <EmptyOutput>{t('No content found.')}</EmptyOutput>
        )}
      </TabsContent>

      <TabsContent value="reasoning" className="mt-0">
        {generation.reasoning ? (
          <div className="rounded-lg border border-border bg-card p-4">
            <StreamingMarkdown content={generation.reasoning} />
          </div>
        ) : (
          <EmptyOutput>{t('No reasoning found.')}</EmptyOutput>
        )}
      </TabsContent>

      <TabsContent value="json" className="mt-0">
        {generation.json ? (
          <CodeBlock
            code={stringifyJsonForDisplay(generation.json, 2)}
            language="json"
            wrapLines
          />
        ) : (
          <EmptyOutput>{t('No JSON found.')}</EmptyOutput>
        )}
      </TabsContent>

      <TabsContent value="toolCalls" className="mt-0">
        {generation.toolCalls.length > 0 ? (
          <CodeBlock
            code={stringifyJsonForDisplay(generation.toolCalls, 2)}
            language="json"
            wrapLines
          />
        ) : (
          <EmptyOutput>{t('No tool calls found.')}</EmptyOutput>
        )}
      </TabsContent>
    </Tabs>
  )
}

/**
 * What a generation made, as far as it was kept: the answer of an `async` text
 * generation, the file of an image, speech or video one, or why there is
 * nothing to show.
 */
export function GenerationOutput({
  projectId,
  generation,
}: {
  projectId: string
  generation: AIGeneration
}) {
  const t = useT()

  if (generation.error) {
    return (
      <GenerationErrorAlert type={generation.error}>
        <GenerationErrorLink
          projectId={projectId}
          error={generation.error}
          model={generation.model}
          guardrailIds={generation.guardrailIds}
        />
      </GenerationErrorAlert>
    )
  }

  if (generation.type === 'text') {
    if (!generation.async) {
      return (
        <GenerationNote>
          {t(
            'The answer of a generation that is not async goes back to the caller and is not kept. Create it with async to read its output here later.',
          )}
        </GenerationNote>
      )
    }
    if (generation.status === 'processing') {
      return (
        <GenerationNote>
          {t('The output appears here when the generation completes.')}
        </GenerationNote>
      )
    }
    if (generation.status !== 'completed') {
      return (
        <GenerationNote>{t('This generation has no output.')}</GenerationNote>
      )
    }
    return <TextOutputTabs key={generation.$id} generation={generation} />
  }

  const file = getGenerationFile(generation)
  if (file) {
    return (
      <GenerationFile
        projectId={projectId}
        bucketId={file.bucketId}
        fileId={file.fileId}
      />
    )
  }
  return (
    <GenerationNote>
      <p>
        {generation.status === 'processing'
          ? t('The file is saved to the bucket when the generation completes.')
          : t('This generation saved no file.')}
      </p>
      {generation.bucketId ? (
        <div className="mt-2 flex items-center gap-2">
          <span className="text-[12px]">{t('Bucket ID')}</span>
          <CopyableId id={generation.bucketId} size="sm" />
        </div>
      ) : null}
    </GenerationNote>
  )
}
