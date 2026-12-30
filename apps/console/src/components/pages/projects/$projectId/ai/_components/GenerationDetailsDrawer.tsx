import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import { Check, FileJson, Link2, Trash2 } from 'lucide-react'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from '@/components/ui/accordion'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { getIntlLocale } from '@/lib/i18n/date-format'
import {
  getGenerationConsoleUrl,
  getRepairStatusBadge,
} from '@/lib/ai/generation-display'
import {
  formatGenerationDuration,
  type AIGeneration,
} from '@/lib/ai/generations'
import { APPWRITE_PROVIDER_ID, splitModel } from '@/lib/ai/providers'
import {
  useAIGeneration,
  useAIGuardrails,
  useAIModel,
  useAIProviders,
  useApiKeys,
} from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { copyResourceAsJson } from '@/lib/utils/context-menu'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DeleteGenerationDialog } from './DeleteGenerationDialog'
import {
  GenerationCost,
  GenerationMode,
  GenerationStatusBadge,
  GenerationType,
} from './GenerationCells'
import { GenerationOutput } from './GenerationOutput'
import { useAIAccess } from './use-ai-access'

interface GenerationDetailsDrawerProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  generationId: string | null
  /** The row of the list, shown while the generation itself loads. */
  listedGeneration?: AIGeneration | null
  onDeleted?: (generationId: string) => void
  deleteDisabled?: boolean
  deleteDisabledTooltip?: string
}

const SECTION_TRIGGER_CLASS =
  'text-[16px] font-medium py-2 cursor-pointer hover:no-underline'

const DETAILS_GRID_CLASS =
  'grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6 -mx-1.5 px-1.5'

function DetailItem({
  label,
  children,
}: {
  label: string
  children: ReactNode
}) {
  return (
    <div className="min-w-0">
      <p className="text-[14px] text-muted-foreground mb-2">{label}</p>
      {children}
    </div>
  )
}

/** A value as text, or a muted hyphen when the API has none. */
function DetailText({
  value,
  mono = false,
}: {
  value: string | number | null | undefined
  mono?: boolean
}) {
  if (value == null || value === '' || value === '-') {
    return <span className="text-[14px] text-muted-foreground">-</span>
  }
  return (
    <p
      className={
        mono
          ? 'break-all font-mono text-[13px] text-foreground'
          : 'text-[14px] text-foreground'
      }
    >
      {value}
    </p>
  )
}

/**
 * The guardrails that found something, by name. One deleted since, or that the
 * member may not read, is only its ID.
 */
function GuardrailsFound({
  projectId,
  guardrailIds,
}: {
  projectId: string
  guardrailIds: string[]
}) {
  const { canSeeGuardrails } = useAIAccess(projectId)
  const { guardrails } = useAIGuardrails(canSeeGuardrails ? projectId : null)

  return (
    <ul className="space-y-1">
      {guardrailIds.map((guardrailId) => {
        const guardrail = guardrails.find((item) => item.$id === guardrailId)
        return (
          <li key={guardrailId} className="min-w-0 truncate text-[14px]">
            {guardrail ? (
              <Link
                to="/projects/$projectId/ai/guardrails"
                params={{ projectId }}
                search={{ guardrailId }}
                className="link-neutral"
              >
                {guardrail.name}
              </Link>
            ) : (
              <DetailText value={guardrailId} mono />
            )}
          </li>
        )
      })}
    </ul>
  )
}

/**
 * The provider, by name, and the model, each linked to the provider's page.
 * Only what is there to open is linked: a provider can be deleted or disabled
 * since, and a model can be gone from its list.
 */
function ProviderAndModel({
  projectId,
  generation,
}: {
  projectId: string
  generation: AIGeneration
}) {
  const t = useT()
  const { canSeeProviders } = useAIAccess(projectId)
  const { providers } = useAIProviders(canSeeProviders ? projectId : null)
  const { providerId, modelId } = splitModel(generation.model)
  const provider = providers.find((item) => item.$id === providerId)
  const { data: model } = useAIModel(
    provider?.enabled ? projectId : null,
    providerId,
    modelId,
  )

  return (
    <>
      <DetailItem label={t('Provider')}>
        {provider ? (
          <p className="min-w-0 truncate text-[14px]">
            <Link
              to="/projects/$projectId/ai/providers/$providerId"
              params={{ projectId, providerId }}
              className="link-neutral"
            >
              {provider.name}
            </Link>
          </p>
        ) : (
          <DetailText value={providerId} mono />
        )}
      </DetailItem>
      <DetailItem label={t('Model')}>
        {model ? (
          <p className="break-all font-mono text-[13px]">
            <Link
              to="/projects/$projectId/ai/providers/$providerId"
              params={{ projectId, providerId }}
              search={{ search: modelId }}
              className="link-neutral"
            >
              {generation.model}
            </Link>
          </p>
        ) : (
          <DetailText value={generation.model} mono />
        )}
      </DetailItem>
    </>
  )
}

/** The API key, by name. One deleted since, or that can't be read, is only its ID. */
function GenerationApiKey({
  projectId,
  keyId,
}: {
  projectId: string
  keyId: string
}) {
  const { canSeeApiKeys } = useAIAccess(projectId)
  const { apiKeys } = useApiKeys(canSeeApiKeys ? projectId : undefined)
  const apiKey = apiKeys.find((item) => item.id === keyId)

  if (!apiKey) return <CopyableId id={keyId} size="sm" />
  return (
    <p className="min-w-0 truncate text-[14px]">
      <Link
        to="/projects/$projectId/api-keys"
        params={{ projectId }}
        search={{ keyId }}
        className="link-neutral"
      >
        {apiKey.name}
      </Link>
    </p>
  )
}

const formatCount = (count: number | null | undefined) =>
  count == null ? null : count.toLocaleString(getIntlLocale())

/** What the generation used: the counts the API reported, under their labels. */
function getUsageItems(
  generation: AIGeneration,
  t: (text: string) => string,
): { label: string; value: string | null }[] {
  if (generation.type === 'video') return []
  const items: { label: string; value: string | null }[] = []
  if (generation.type === 'speech' && generation.inputCharacters != null) {
    items.push({
      label: t('Input characters'),
      value: formatCount(generation.inputCharacters),
    })
  }
  if (generation.inputTokens != null || generation.outputTokens != null) {
    items.push(
      { label: t('Input tokens'), value: formatCount(generation.inputTokens) },
      {
        label: t('Output tokens'),
        value: formatCount(generation.outputTokens),
      },
    )
    if (generation.type === 'text') {
      items.push(
        {
          label: t('Cache read tokens'),
          value: formatCount(generation.cacheReadTokens),
        },
        {
          label: t('Cache write tokens'),
          value: formatCount(generation.cacheWriteTokens),
        },
        {
          label: t('Reasoning tokens'),
          value: formatCount(generation.reasoningTokens),
        },
      )
    }
  }
  return items
}

export function GenerationDetailsDrawer({
  open,
  onOpenChange,
  projectId,
  generationId,
  listedGeneration = null,
  onDeleted,
  deleteDisabled = false,
  deleteDisabledTooltip,
}: GenerationDetailsDrawerProps) {
  const t = useT()
  const [deleteDialogOpen, setDeleteDialogOpen] = useState(false)
  const [copiedLink, setCopiedLink] = useState(false)
  const [copiedJson, setCopiedJson] = useState(false)

  const query = useAIGeneration(open ? projectId : null, generationId)
  const generation = query.data ?? listedGeneration

  // A copied link can point at a generation that was deleted since: say so
  // once, and close.
  const failedGenerationId = useRef<string | null>(null)
  useEffect(() => {
    if (!open || !generationId) {
      failedGenerationId.current = null
      return
    }
    // One the Console has, from the list or from creating it, stays open: the
    // API logs a generation a moment after it answers.
    if (!query.isError || generation) return
    if (failedGenerationId.current === generationId) return
    failedGenerationId.current = generationId
    toast.error(getErrorMessage(query.error, t('Failed to load generation')))
    onOpenChange(false)
  }, [
    open,
    generationId,
    query.isError,
    query.error,
    generation,
    onOpenChange,
    t,
  ])

  if (!generation) return null

  const handleCopyLink = () => {
    void navigator.clipboard.writeText(
      getGenerationConsoleUrl(projectId, generation.$id),
    )
    setCopiedLink(true)
    setTimeout(() => setCopiedLink(false), 2000)
  }

  const handleCopyJson = async () => {
    const copied = await copyResourceAsJson(() => generation)
    if (copied) {
      setCopiedJson(true)
      setTimeout(() => setCopiedJson(false), 2000)
    }
  }

  const usageItems = getUsageItems(generation, t)
  const repairStatus =
    generation.type === 'text' ? generation.repairStatus : null
  const repairBadge = repairStatus ? getRepairStatusBadge(repairStatus) : null

  const deleteButton = (
    <Button
      variant="ghost"
      size="sm"
      className="h-8 w-8 p-0 cursor-pointer"
      onClick={() => setDeleteDialogOpen(true)}
      disabled={deleteDisabled}
      aria-label={t('Delete')}
    >
      <Trash2 className="h-4 w-4" />
    </Button>
  )

  return (
    <>
      <BaseDrawer
        open={open}
        onOpenChange={onOpenChange}
        title=""
        description={t('Generation details')}
        maxWidth="sm:max-w-[700px]"
        contentClassName="overflow-hidden"
        disableAutoFocus={true}
        headerLeading={
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              className="h-8 shrink-0 text-[13px]"
              onClick={() => void handleCopyJson()}
            >
              {copiedJson ? (
                <Check className="me-1.5 h-4 w-4 text-emerald-500" />
              ) : (
                <FileJson className="me-1.5 h-4 w-4" />
              )}
              {t('Copy as JSON')}
            </Button>
          </div>
        }
        headerActions={
          <>
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  variant="ghost"
                  size="sm"
                  className="h-8 w-8 p-0 cursor-pointer"
                  onClick={handleCopyLink}
                  aria-label={t('Copy link')}
                >
                  {copiedLink ? (
                    <Check className="h-4 w-4 text-emerald-500" />
                  ) : (
                    <Link2 className="h-4 w-4" />
                  )}
                </Button>
              </TooltipTrigger>
              <TooltipContent>
                <p>{copiedLink ? t('Link copied!') : t('Copy link')}</p>
              </TooltipContent>
            </Tooltip>
            <Tooltip>
              <TooltipTrigger asChild>
                {deleteDisabled ? (
                  <span tabIndex={0}>{deleteButton}</span>
                ) : (
                  deleteButton
                )}
              </TooltipTrigger>
              <TooltipContent>
                <p>
                  {deleteDisabled && deleteDisabledTooltip
                    ? deleteDisabledTooltip
                    : t('Delete')}
                </p>
              </TooltipContent>
            </Tooltip>
          </>
        }
      >
        <>
          <div className="border-b border-border flex-shrink-0" />

          <ScrollArea className="flex-1 min-h-0">
            <div className="px-6 py-6 space-y-8">
              <Accordion
                type="multiple"
                defaultValue={['details', 'usage', 'structured', 'output']}
                className="w-full"
              >
                <AccordionItem value="details" className="border-none">
                  <AccordionTrigger className={SECTION_TRIGGER_CLASS}>
                    {t('Details')}
                  </AccordionTrigger>
                  <AccordionContent className="pt-4 overflow-visible">
                    <div className={DETAILS_GRID_CLASS}>
                      <DetailItem label={t('Generation ID')}>
                        <CopyableId id={generation.$id} size="sm" />
                      </DetailItem>
                      <DetailItem label={t('Type')}>
                        <GenerationType
                          type={generation.type}
                          className="text-[14px]"
                        />
                      </DetailItem>
                      <ProviderAndModel
                        projectId={projectId}
                        generation={generation}
                      />
                      <DetailItem label={t('Status')}>
                        <GenerationStatusBadge status={generation.status} />
                      </DetailItem>
                      <DetailItem label={t('Mode')}>
                        <p className="text-[14px] text-foreground">
                          <GenerationMode generation={generation} />
                        </p>
                      </DetailItem>
                      <DetailItem label={t('Duration')}>
                        <DetailText
                          value={formatGenerationDuration(generation.duration)}
                          mono
                        />
                      </DetailItem>
                      <DetailItem label={t('Created')}>
                        <DateTooltip date={generation.$createdAt} />
                      </DetailItem>

                      {generation.type === 'text' && (
                        <>
                          <DetailItem label={t('Time to first token')}>
                            <DetailText
                              value={formatGenerationDuration(
                                generation.timeToFirstToken,
                              )}
                              mono
                            />
                          </DetailItem>
                          <DetailItem label={t('Finish reason')}>
                            <DetailText value={generation.finishReason} mono />
                          </DetailItem>
                        </>
                      )}

                      <DetailItem label={t('API key')}>
                        {generation.apiKeyId ? (
                          <GenerationApiKey
                            projectId={projectId}
                            keyId={generation.apiKeyId}
                          />
                        ) : (
                          <DetailText value={null} />
                        )}
                      </DetailItem>

                      {/* Guardrails check text generations only. */}
                      {generation.type === 'text' && (
                        <DetailItem label={t('Triggered guardrails')}>
                          {generation.guardrailIds?.length ? (
                            <GuardrailsFound
                              projectId={projectId}
                              guardrailIds={generation.guardrailIds}
                            />
                          ) : (
                            <DetailText value={null} />
                          )}
                        </DetailItem>
                      )}

                      {generation.type === 'image' && (
                        <>
                          <DetailItem label={t('Size')}>
                            <DetailText value={generation.size} mono />
                          </DetailItem>
                          <DetailItem label={t('Quality')}>
                            <DetailText value={generation.quality} mono />
                          </DetailItem>
                        </>
                      )}

                      {generation.type === 'speech' && (
                        <>
                          <DetailItem label={t('Voice')}>
                            <DetailText value={generation.voice} mono />
                          </DetailItem>
                          <DetailItem label={t('Format')}>
                            <DetailText value={generation.format} mono />
                          </DetailItem>
                          <DetailItem label={t('Speed')}>
                            <DetailText
                              value={
                                generation.speed == null
                                  ? null
                                  : `${generation.speed}×`
                              }
                              mono
                            />
                          </DetailItem>
                          <DetailItem label={t('Output length')}>
                            <DetailText
                              value={formatGenerationDuration(
                                generation.outputDuration,
                              )}
                              mono
                            />
                          </DetailItem>
                        </>
                      )}

                      {generation.type === 'video' && (
                        <>
                          <DetailItem label={t('Requested length')}>
                            <DetailText
                              value={formatGenerationDuration(
                                generation.seconds,
                              )}
                              mono
                            />
                          </DetailItem>
                          <DetailItem label={t('Resolution')}>
                            <DetailText value={generation.resolution} mono />
                          </DetailItem>
                          <DetailItem label={t('Aspect ratio')}>
                            <DetailText value={generation.aspectRatio} mono />
                          </DetailItem>
                          <DetailItem label={t('Output length')}>
                            <DetailText
                              value={formatGenerationDuration(
                                generation.outputDuration,
                              )}
                              mono
                            />
                          </DetailItem>
                        </>
                      )}
                    </div>
                  </AccordionContent>
                </AccordionItem>

                {(usageItems.length > 0 || generation.cost != null) && (
                  <AccordionItem value="usage" className="border-none">
                    <AccordionTrigger className={SECTION_TRIGGER_CLASS}>
                      {t('Cost and usage')}
                    </AccordionTrigger>
                    <AccordionContent className="pt-4 overflow-visible">
                      <div className={DETAILS_GRID_CLASS}>
                        <DetailItem label={t('Cost')}>
                          {generation.cost == null &&
                          splitModel(generation.model).providerId !==
                            APPWRITE_PROVIDER_ID ? (
                            <p className="text-[14px] text-muted-foreground">
                              {t('Billed by your provider')}
                            </p>
                          ) : (
                            <p className="font-mono text-[13px] text-foreground">
                              <GenerationCost generation={generation} />
                            </p>
                          )}
                        </DetailItem>
                        {usageItems.map((item) => (
                          <DetailItem key={item.label} label={item.label}>
                            <DetailText value={item.value} mono />
                          </DetailItem>
                        ))}
                      </div>
                    </AccordionContent>
                  </AccordionItem>
                )}

                {generation.type === 'text' && repairBadge && (
                  <AccordionItem value="structured" className="border-none">
                    <AccordionTrigger className={SECTION_TRIGGER_CLASS}>
                      {t('Structured output')}
                    </AccordionTrigger>
                    <AccordionContent className="pt-4 overflow-visible">
                      <div className={DETAILS_GRID_CLASS}>
                        <DetailItem label={t('JSON repair')}>
                          <Badge variant={repairBadge.variant}>
                            {t(repairBadge.label)}
                          </Badge>
                        </DetailItem>
                        <DetailItem label={t('Extra model calls')}>
                          <DetailText value={generation.repairs} mono />
                        </DetailItem>
                      </div>
                    </AccordionContent>
                  </AccordionItem>
                )}

                <AccordionItem value="output" className="border-none">
                  <AccordionTrigger className={SECTION_TRIGGER_CLASS}>
                    {generation.error ? t('Error') : t('Output')}
                  </AccordionTrigger>
                  <AccordionContent className="pt-4 overflow-visible">
                    <div className="-mx-1.5 px-1.5">
                      <GenerationOutput
                        projectId={projectId}
                        generation={generation}
                      />
                    </div>
                  </AccordionContent>
                </AccordionItem>
              </Accordion>
            </div>
          </ScrollArea>
        </>
      </BaseDrawer>
      <DeleteGenerationDialog
        projectId={projectId}
        generationId={deleteDialogOpen ? generation.$id : null}
        onOpenChange={setDeleteDialogOpen}
        onDeleted={(deletedId) => {
          onOpenChange(false)
          onDeleted?.(deletedId)
        }}
      />
    </>
  )
}
