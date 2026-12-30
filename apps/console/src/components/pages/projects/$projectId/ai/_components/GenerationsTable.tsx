import { Copy, FileJson, Link2, Trash2 } from 'lucide-react'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { Checkbox } from '@/components/ui/checkbox'
import { Skeleton } from '@/components/ui/skeleton'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  MenuItemContent,
  MenuItemIcon,
} from '@/components/global/shared/ContextMenuIcon'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import {
  LOGS_TABLE_END_CELL_CLASS,
  LOGS_TABLE_HEAD_CLASS,
  LOGS_TABLE_START_CELL_CLASS,
  LogsChip,
  LogsDuration,
} from '@/components/global/shared/LogsTable'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { getGenerationConsoleUrl } from '@/lib/ai/generation-display'
import {
  AI_GENERATION_TYPE_LABELS,
  formatGenerationDuration,
  type AIGeneration,
} from '@/lib/ai/generations'
import { fetchAIGeneration } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { copyResourceAsJson, copyToClipboard } from '@/lib/utils/context-menu'
import {
  GenerationCost,
  GenerationMode,
  GenerationStatusBadge,
  GenerationUsage,
} from './GenerationCells'

// The layout of the function executions list, with the columns of a generation.
const TABLE_CLASS = 'w-full min-w-[76.25rem] table-fixed'

// Narrower padding than the executions list, so a model's name fits next to
// the cost in a 1440px window.
const CELL_CLASS = 'min-w-0 px-3 py-3'

const HEAD_CLASS = cn(LOGS_TABLE_HEAD_CLASS, 'px-3')

function GenerationsColGroup() {
  return (
    <colgroup>
      <col className="w-10" />
      <col className="w-[9rem]" />
      <col className="w-[5rem]" />
      <col />
      <col className="w-[7rem]" />
      <col className="w-[6rem]" />
      <col className="w-[9.75rem]" />
      <col className="w-[6rem]" />
      <col className="w-[6rem]" />
      <col className="w-[6.5rem]" />
      <col className="w-[4.5rem]" />
    </colgroup>
  )
}

function GenerationsTableHead({
  allSelected,
  someSelected,
  onToggleAll,
}: {
  allSelected?: boolean
  someSelected?: boolean
  onToggleAll?: () => void
}) {
  const t = useT()
  return (
    <TableHeader>
      <TableRow className="border-b border-border hover:bg-transparent">
        <TableHead className="sticky top-0 z-10 w-[40px] bg-background px-4 shadow-[inset_0_-1px_0_var(--border)]">
          <Checkbox
            checked={
              allSelected ? true : someSelected ? 'indeterminate' : false
            }
            onCheckedChange={onToggleAll}
            aria-label={t('Select all')}
          />
        </TableHead>
        <TableHead className={cn(HEAD_CLASS, LOGS_TABLE_START_CELL_CLASS)}>
          {t('Generation ID')}
        </TableHead>
        <TableHead className={HEAD_CLASS}>{t('Type')}</TableHead>
        <TableHead className={HEAD_CLASS}>{t('Model')}</TableHead>
        <TableHead className={HEAD_CLASS}>{t('Status')}</TableHead>
        <TableHead className={HEAD_CLASS}>{t('Mode')}</TableHead>
        <TableHead className={HEAD_CLASS}>{t('Usage')}</TableHead>
        <TableHead className={HEAD_CLASS}>{t('Cost')}</TableHead>
        <TableHead className={HEAD_CLASS}>{t('Duration')}</TableHead>
        <TableHead className={HEAD_CLASS}>{t('Created')}</TableHead>
        <TableHead className={cn(HEAD_CLASS, LOGS_TABLE_END_CELL_CLASS)} />
      </TableRow>
    </TableHeader>
  )
}

interface GenerationsTableProps {
  projectId: string
  generations: AIGeneration[]
  selectedGenerationIds: Set<string>
  onToggleGeneration: (generationId: string) => void
  onToggleAll: () => void
  /** The generation whose details are open, so its row stays marked. */
  activeGenerationId: string | null
  onOpenGeneration: (generationId: string) => void
  onDeleteGeneration: (generationId: string) => void
  deleteDisabled: boolean
  /** Added to the scroll container of the table. */
  className?: string
}

/**
 * The generations list, edge to edge, in the layout of a function's
 * executions: it scrolls under its sticky header, and the page draws the
 * pagination below it.
 */
export function GenerationsTable({
  projectId,
  generations,
  selectedGenerationIds,
  onToggleGeneration,
  onToggleAll,
  activeGenerationId,
  onOpenGeneration,
  onDeleteGeneration,
  deleteDisabled,
  className,
}: GenerationsTableProps) {
  const t = useT()
  const allSelected =
    generations.length > 0 &&
    generations.every((generation) => selectedGenerationIds.has(generation.$id))
  const someSelected = selectedGenerationIds.size > 0 && !allSelected

  return (
    <div
      className={cn('relative min-h-0 min-w-0 flex-1 overflow-auto', className)}
    >
      <Table withScrollContainer={false} className={TABLE_CLASS}>
        <GenerationsColGroup />
        <GenerationsTableHead
          allSelected={allSelected}
          someSelected={someSelected}
          onToggleAll={onToggleAll}
        />
        <TableBody>
          {generations.map((generation) => {
            const generationId = generation.$id
            const isChecked = selectedGenerationIds.has(generationId)
            const isActive = activeGenerationId === generationId
            return (
              <TableRow
                key={generationId}
                role="button"
                tabIndex={0}
                data-state={isActive ? 'selected' : undefined}
                className={cn(
                  'cursor-pointer',
                  isActive && 'bg-muted/60 hover:bg-muted/60',
                )}
                onClick={(event) => {
                  const target = event.target as HTMLElement
                  if (
                    target.closest(
                      'a, button, [role="checkbox"], [role="menuitem"]',
                    )
                  ) {
                    return
                  }
                  onOpenGeneration(generationId)
                }}
                onKeyDown={(event) => {
                  // Keys pressed on a control inside the row belong to it.
                  if (event.target !== event.currentTarget) return
                  if (event.key === 'Enter' || event.key === ' ') {
                    event.preventDefault()
                    onOpenGeneration(generationId)
                  }
                }}
              >
                <TableCell
                  onClick={(event) => event.stopPropagation()}
                  className="px-4 py-3"
                >
                  <Checkbox
                    checked={isChecked}
                    onCheckedChange={() => onToggleGeneration(generationId)}
                    aria-label={t('Select row')}
                  />
                </TableCell>
                <TableCell
                  className={cn(CELL_CLASS, LOGS_TABLE_START_CELL_CLASS)}
                >
                  <CopyableId
                    id={generationId}
                    size="sm"
                    constrainToContainer
                  />
                </TableCell>
                <TableCell className={cn(CELL_CLASS, 'whitespace-nowrap')}>
                  <LogsChip>
                    {t(
                      AI_GENERATION_TYPE_LABELS[generation.type] ??
                        generation.type,
                    )}
                  </LogsChip>
                </TableCell>
                <TableCell className={CELL_CLASS}>
                  <span
                    className="block truncate font-mono text-[12px] text-foreground"
                    title={generation.model}
                    dir="ltr"
                  >
                    {generation.model}
                  </span>
                </TableCell>
                <TableCell className={CELL_CLASS}>
                  <GenerationStatusBadge status={generation.status} />
                </TableCell>
                <TableCell className={cn(CELL_CLASS, 'whitespace-nowrap')}>
                  <LogsChip>
                    <GenerationMode generation={generation} />
                  </LogsChip>
                </TableCell>
                <TableCell
                  className={cn(
                    CELL_CLASS,
                    'truncate whitespace-nowrap font-mono text-[12px] text-muted-foreground',
                  )}
                >
                  <GenerationUsage generation={generation} />
                </TableCell>
                <TableCell
                  className={cn(
                    CELL_CLASS,
                    'whitespace-nowrap font-mono text-[12px] tabular-nums text-foreground',
                  )}
                >
                  <GenerationCost generation={generation} />
                </TableCell>
                <TableCell className={CELL_CLASS}>
                  <LogsDuration>
                    {formatGenerationDuration(generation.duration)}
                  </LogsDuration>
                </TableCell>
                <TableCell className={CELL_CLASS}>
                  <DateTooltip
                    date={generation.$createdAt}
                    className="text-[12px] text-muted-foreground"
                  />
                </TableCell>
                <TableCell
                  className={cn(
                    CELL_CLASS,
                    LOGS_TABLE_END_CELL_CLASS,
                    'text-end',
                  )}
                >
                  <GenerationRowActions
                    projectId={projectId}
                    generation={generation}
                    onDelete={() => onDeleteGeneration(generationId)}
                    deleteDisabled={deleteDisabled}
                  />
                </TableCell>
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
    </div>
  )
}

/** The table while its first page loads, as the executions list shows it. */
export function GenerationsTableSkeleton({ rowCount }: { rowCount: number }) {
  const t = useT()
  return (
    <div
      className="relative min-h-0 min-w-0 flex-1 overflow-auto"
      role="status"
      aria-live="polite"
      aria-busy="true"
      aria-label={t('Loading generations...')}
    >
      <Table withScrollContainer={false} className={TABLE_CLASS}>
        <GenerationsColGroup />
        <GenerationsTableHead />
        <TableBody>
          {Array.from({ length: rowCount }, (_, index) => (
            <TableRow
              key={index}
              className="pointer-events-none hover:bg-transparent"
              aria-hidden
            >
              <TableCell className="px-4 py-3">
                <Skeleton className="h-4 w-4" />
              </TableCell>
              <TableCell
                className={cn(CELL_CLASS, LOGS_TABLE_START_CELL_CLASS)}
              >
                <Skeleton className="h-4 w-32 max-w-full" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-5 w-12 rounded px-1.5" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-3.5 w-full max-w-[12rem]" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-5 w-20 rounded-full" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-5 w-14 rounded px-1.5" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-3.5 w-24" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-3.5 w-14" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-3.5 w-14" />
              </TableCell>
              <TableCell className={CELL_CLASS}>
                <Skeleton className="h-3.5 w-[6.5rem] max-w-full" />
              </TableCell>
              <TableCell
                className={cn(CELL_CLASS, LOGS_TABLE_END_CELL_CLASS)}
              />
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}

function GenerationRowActions({
  projectId,
  generation,
  onDelete,
  deleteDisabled,
}: {
  projectId: string
  generation: AIGeneration
  onDelete: () => void
  deleteDisabled: boolean
}) {
  const t = useT()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <RowActionsMenuTrigger />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>
            <MenuItemIcon icon={Copy} />
            {t('Copy')}
          </DropdownMenuSubTrigger>
          <DropdownMenuSubContent>
            <DropdownMenuItem
              onClick={() => void copyToClipboard('ID', generation.$id)}
            >
              <MenuItemContent icon={Copy}>{t('Copy ID')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() =>
                void copyToClipboard(
                  'Link',
                  getGenerationConsoleUrl(projectId, generation.$id),
                )
              }
            >
              <MenuItemContent icon={Link2}>{t('Copy link')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() =>
                void copyResourceAsJson(
                  () => fetchAIGeneration(projectId, generation.$id),
                  { fallback: generation },
                )
              }
            >
              <MenuItemContent icon={FileJson}>
                {t('Copy as JSON')}
              </MenuItemContent>
            </DropdownMenuItem>
          </DropdownMenuSubContent>
        </DropdownMenuSub>
        <DropdownMenuSeparator />
        <DropdownMenuItem disabled={deleteDisabled} onClick={onDelete}>
          <MenuItemContent icon={Trash2}>{t('Delete')}</MenuItemContent>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
