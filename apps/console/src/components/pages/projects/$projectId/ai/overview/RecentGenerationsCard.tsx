import { Link, useNavigate } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { getIntlLocale } from '@/lib/i18n/date-format'
import type { AIGeneration } from '@/lib/ai/generations'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { DisabledTooltip } from '../_components/DisabledTooltip'
import {
  GenerationCost,
  GenerationStatusBadge,
  GenerationType,
} from '../_components/GenerationCells'
import { OverviewCardBody } from './OverviewCardBody'

/** How many generations the overview lists. */
export const OVERVIEW_GENERATIONS_LIMIT = 5

const HEAD_CLASS =
  'py-2.5 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

/** The newest generations, each opening its details on the Generations tab. */
export function RecentGenerationsCard({
  projectId,
  generations,
  total,
  isLoading,
  error,
  onRetry,
  createDisabledTooltip,
}: {
  projectId: string
  /** Newest first. */
  generations: AIGeneration[]
  total: number
  isLoading: boolean
  error: unknown
  onRetry: () => void
  /** Why the member can't create a generation. Disables the button. */
  createDisabledTooltip?: string
}) {
  const t = useT()
  const navigate = useNavigate()
  const visible = generations.slice(0, OVERVIEW_GENERATIONS_LIMIT)
  const hasRows = visible.length > 0

  const createButton = (
    <DisabledTooltip tooltip={createDisabledTooltip}>
      {createDisabledTooltip ? (
        <Button
          type="button"
          size="sm"
          variant="outline"
          className="h-8 text-[13px]"
          disabled
        >
          {t('Create generation')}
        </Button>
      ) : (
        <Button size="sm" variant="outline" className="h-8 text-[13px]" asChild>
          <Link
            to="/projects/$projectId/ai/generations"
            params={{ projectId }}
            search={{ create: 'text' }}
            {...analyticsAttrs('create-generation')}
          >
            {t('Create generation')}
          </Link>
        </Button>
      )}
    </DisabledTooltip>
  )

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex h-16 items-center justify-between gap-3 px-6">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-5 text-foreground">
            {t('Recent generations')}
          </h3>
          <p className="h-4 truncate text-[12px] leading-4 text-muted-foreground">
            {isLoading && !hasRows ? (
              <span className="inline-block h-3 w-28 animate-pulse rounded bg-muted align-middle" />
            ) : hasRows ? (
              total === 1 ? (
                t('1 generation')
              ) : (
                t('{count} generations').replace(
                  '{count}',
                  total.toLocaleString(getIntlLocale()),
                )
              )
            ) : (
              t('No generations yet')
            )}
          </p>
        </div>
        {createButton}
      </div>
      <div className="border-t border-border" />
      {hasRows ? (
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent">
              <TableHead className={`${HEAD_CLASS} pe-4 ps-6`}>
                {t('Generation ID')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} hidden px-4 sm:table-cell`}>
                {t('Type')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} hidden px-4 md:table-cell`}>
                {t('Model')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} px-4`}>
                {t('Status')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} px-4`}>
                {t('Cost')}
              </TableHead>
              <TableHead
                className={`${HEAD_CLASS} hidden pe-6 ps-4 text-end sm:table-cell`}
              >
                {t('Created')}
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {visible.map((generation) => (
              <TableRow
                key={generation.$id}
                className="cursor-pointer border-border"
                onClick={(event) => {
                  // The ID's copy button stays a copy, not a navigation.
                  if ((event.target as HTMLElement).closest('button')) return
                  void navigate({
                    to: '/projects/$projectId/ai/generations',
                    params: { projectId },
                    search: { generationId: generation.$id },
                  })
                }}
              >
                <TableCell className="py-3 pe-4 ps-6">
                  <CopyableId id={generation.$id} size="sm" />
                </TableCell>
                <TableCell className="hidden px-4 py-3 sm:table-cell">
                  <GenerationType type={generation.type} />
                </TableCell>
                <TableCell className="hidden max-w-[280px] px-4 py-3 md:table-cell">
                  <span
                    className="block truncate font-mono text-[12px] text-foreground"
                    title={generation.model}
                    dir="ltr"
                  >
                    {generation.model}
                  </span>
                </TableCell>
                <TableCell className="px-4 py-3">
                  <GenerationStatusBadge status={generation.status} />
                </TableCell>
                <TableCell className="whitespace-nowrap px-4 py-3 font-mono text-[12px] tabular-nums text-foreground">
                  <GenerationCost generation={generation} />
                </TableCell>
                <TableCell className="hidden py-3 pe-6 ps-4 text-end sm:table-cell">
                  <DateTooltip
                    date={generation.$createdAt}
                    className="text-[12px] text-muted-foreground"
                  />
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      ) : (
        <OverviewCardBody
          isLoading={isLoading}
          error={error}
          errorTitle={t('Failed to load generations')}
          onRetry={onRetry}
          emptyTitle={t('No generations yet')}
          emptyDescription={t(
            'Create one here to try a model, or from your app with an SDK.',
          )}
        />
      )}
      {hasRows ? (
        // Same footer as the overview's other cards.
        <div className="flex h-[68px] items-center justify-end border-t border-border bg-muted/30 px-6">
          <Button
            size="sm"
            variant="outline"
            className="h-9 text-[13px]"
            asChild
          >
            <Link
              to="/projects/$projectId/ai/generations"
              params={{ projectId }}
            >
              {t('View all')}
            </Link>
          </Button>
        </div>
      ) : null}
    </div>
  )
}
