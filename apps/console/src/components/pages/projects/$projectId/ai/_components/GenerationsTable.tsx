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
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import type { AIGeneration } from '@/lib/appwrite/ai'
import { getGenerationConsoleUrl } from '@/lib/ai/generation-display'
import { formatGenerationDuration } from '@/lib/ai/generations'
import { fetchAIGeneration } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { copyResourceAsJson, copyToClipboard } from '@/lib/utils/context-menu'
import {
  GenerationMode,
  GenerationStatusBadge,
  GenerationType,
  GenerationUsage,
} from './GenerationCells'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

const MONO_CELL_CLASS = 'px-4 py-3 font-mono text-[12px] text-muted-foreground'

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
  /** Added to the frame of the table, for a parent that draws its own. */
  className?: string
}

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
      className={cn(
        'overflow-hidden rounded-lg border border-border bg-card',
        className,
      )}
    >
      <Table>
        <TableHeader>
          <TableRow className="border-b border-border hover:bg-transparent">
            <TableHead className="w-[40px] px-4">
              <Checkbox
                checked={
                  allSelected ? true : someSelected ? 'indeterminate' : false
                }
                onCheckedChange={onToggleAll}
                aria-label={t('Select all')}
              />
            </TableHead>
            <TableHead className={HEAD_CLASS}>{t('Generation ID')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Type')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Model')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Status')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Mode')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Usage')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Duration')}</TableHead>
            <TableHead className={cn(HEAD_CLASS, 'text-end')}>
              {t('Created')}
            </TableHead>
            <TableHead className={cn(HEAD_CLASS, 'w-[56px] text-end')} />
          </TableRow>
        </TableHeader>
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
                  'cursor-pointer border-b border-border/50 transition-colors',
                  isChecked
                    ? 'bg-muted'
                    : isActive
                      ? 'bg-muted/60 hover:bg-muted/60'
                      : 'hover:bg-muted/30',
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
                <TableCell className="px-4 py-3">
                  <CopyableId id={generationId} size="sm" />
                </TableCell>
                <TableCell className="px-4 py-3">
                  <GenerationType type={generation.type} />
                </TableCell>
                <TableCell className="max-w-[280px] px-4 py-3">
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
                <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                  <GenerationMode generation={generation} />
                </TableCell>
                <TableCell className={cn(MONO_CELL_CLASS, 'whitespace-nowrap')}>
                  <GenerationUsage generation={generation} />
                </TableCell>
                <TableCell className={cn(MONO_CELL_CLASS, 'whitespace-nowrap')}>
                  {formatGenerationDuration(generation.duration)}
                </TableCell>
                <TableCell className="px-4 py-3 text-end">
                  <DateTooltip
                    date={generation.$createdAt}
                    className="text-[12px] text-muted-foreground"
                  />
                </TableCell>
                <TableCell className="px-4 py-3 text-end">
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
