import type { ReactNode } from 'react'
import { AIGuardrailType, type Models } from '@appwrite.io/console'
import { CopyableId } from '@/components/global/shared/CopyableId'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  AI_GUARDRAIL_LIST_FIELDS,
  AI_PERSONAL_DATA_TYPES,
} from '@/lib/ai/guardrails'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import {
  getGuardrailTargetsLabel,
  GuardrailActionBadge,
  GuardrailType,
} from '../../_components/GuardrailCells'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

/** Entries of a guardrail's list shown before they are counted. */
const SHOWN_ENTRIES = 2

interface GuardrailsTableProps {
  guardrails: Models.AiGuardrail[]
  /** Opens a guardrail. Without it the table is a static preview. */
  onOpen?: (guardrail: Models.AiGuardrail) => void
  renderActions?: (guardrail: Models.AiGuardrail) => ReactNode
  className?: string
}

/** The guardrails of a project, oldest first. */
export function GuardrailsTable({
  guardrails,
  onOpen,
  renderActions,
  className,
}: GuardrailsTableProps) {
  const t = useT()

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
            <TableHead className={HEAD_CLASS}>{t('Guardrail ID')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Name')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Type')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Looks for')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('What it checks')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Action')}</TableHead>
            <TableHead className={cn(HEAD_CLASS, 'w-[60px] text-end')} />
          </TableRow>
        </TableHeader>
        <TableBody>
          {guardrails.map((guardrail) => (
            <TableRow
              key={guardrail.$id}
              className={cn(
                'border-b border-border/50 transition-colors',
                onOpen && 'cursor-pointer hover:bg-muted/30',
              )}
              onClick={(event) => {
                const target = event.target as HTMLElement
                if (target.closest('button') || target.closest('[role="menu"]'))
                  return
                onOpen?.(guardrail)
              }}
            >
              <TableCell className="px-4 py-3">
                <CopyableId id={guardrail.$id} size="xs" />
              </TableCell>
              <TableCell className="px-4 py-3 text-[13px] font-medium text-foreground">
                {onOpen ? (
                  <button
                    type="button"
                    className="cursor-pointer text-start"
                    onClick={() => onOpen(guardrail)}
                  >
                    {guardrail.name}
                  </button>
                ) : (
                  guardrail.name
                )}
              </TableCell>
              <TableCell className="px-4 py-3">
                <GuardrailType type={guardrail.type} />
              </TableCell>
              <TableCell className="px-4 py-3">
                <LooksFor guardrail={guardrail} />
              </TableCell>
              <TableCell className="px-4 py-3 text-[13px] text-foreground">
                {getGuardrailTargetsLabel(guardrail.targets, t)}
              </TableCell>
              <TableCell className="px-4 py-3">
                <GuardrailActionBadge action={guardrail.action} />
              </TableCell>
              <TableCell className="px-4 py-3 text-end">
                <div
                  className="flex justify-end"
                  onClick={(event) => event.stopPropagation()}
                >
                  {renderActions?.(guardrail)}
                </div>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}

/** The first entries of the guardrail's list, and how many more it has. */
function LooksFor({ guardrail }: { guardrail: Models.AiGuardrail }) {
  const t = useT()
  const field = AI_GUARDRAIL_LIST_FIELDS[guardrail.type]
  if (!field) {
    return (
      <span className="text-[13px] text-muted-foreground">
        {t('Keys, tokens and passwords')}
      </span>
    )
  }
  const entries =
    field === 'personalDataTypes'
      ? guardrail.personalDataTypes.map((type) =>
          t(
            AI_PERSONAL_DATA_TYPES.find((item) => item.id === type)?.label ??
              type,
          ),
        )
      : guardrail[field]
  const more = entries.length - SHOWN_ENTRIES

  return (
    <span
      className="flex max-w-[260px] items-center gap-1.5 text-[13px] text-foreground"
      title={entries.join(', ')}
    >
      <span
        dir={guardrail.type === AIGuardrailType.Regex ? 'ltr' : 'auto'}
        className={cn(
          'truncate',
          guardrail.type === AIGuardrailType.Regex && 'font-mono text-[12px]',
        )}
      >
        {entries.slice(0, SHOWN_ENTRIES).join(', ')}
      </span>
      {more > 0 ? (
        <span className="shrink-0 text-muted-foreground">+{more}</span>
      ) : null}
    </span>
  )
}
