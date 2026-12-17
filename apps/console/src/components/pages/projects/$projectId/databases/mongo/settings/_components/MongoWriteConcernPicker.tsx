import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { DisabledReason } from './DisabledReason'

/**
 * The API's sync modes, as the replica set's default write concern:
 * `async` pins `w: 1`, `sync` waits for one secondary (`w: 2`) and `quorum`
 * is `w: "majority"`.
 */
export const MONGO_WRITE_CONCERN_OPTIONS = [
  {
    value: 'async',
    label: 'Primary',
    writeConcern: 'w: 1',
    summary: 'Fastest writes. Secondaries may lag briefly.',
  },
  {
    value: 'sync',
    label: 'One secondary',
    writeConcern: 'w: 2',
    summary: 'Each write reaches a secondary before it is acknowledged.',
  },
  {
    value: 'quorum',
    label: 'Majority',
    writeConcern: 'w: "majority"',
    summary:
      'A majority of members hold each write, so it survives a failover.',
  },
] as const

export function mongoWriteConcernLabel(syncMode: string | null | undefined) {
  return (
    MONGO_WRITE_CONCERN_OPTIONS.find((option) => option.value === syncMode)
      ?.label ?? MONGO_WRITE_CONCERN_OPTIONS[0].label
  )
}

type MongoWriteConcernPickerProps = {
  syncMode: string
  onSyncModeChange: (value: string) => void
  disabled?: boolean
  /** Sync modes that cannot be picked, each row explaining why on hover. */
  disabledValues?: readonly string[]
  /** Why the `disabledValues` rows cannot be picked. */
  disabledValuesReason?: string
}

export function MongoWriteConcernPicker({
  syncMode,
  onSyncModeChange,
  disabled = false,
  disabledValues = [],
  disabledValuesReason,
}: MongoWriteConcernPickerProps) {
  const t = useT()

  return (
    <Table>
      <TableHeader>
        <TableRow className="hover:bg-transparent border-b border-border">
          <TableHead className="w-[40px] px-6 py-3" />
          <TableHead className="px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
            {t('Acknowledged by')}
          </TableHead>
          <TableHead className="px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
            {t('Write concern')}
          </TableHead>
          <TableHead className="px-6 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
            {t('Summary')}
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {MONGO_WRITE_CONCERN_OPTIONS.map((option) => {
          const isSelected = syncMode === option.value
          const optionDisabled = disabledValues.includes(option.value)
          const rowDisabled = disabled || optionDisabled
          return (
            <DisabledReason
              key={option.value}
              reason={
                optionDisabled && !disabled ? disabledValuesReason : undefined
              }
              asChild
            >
              <TableRow
                tabIndex={rowDisabled ? -1 : 0}
                aria-selected={isSelected}
                aria-disabled={rowDisabled || undefined}
                onClick={() => {
                  if (rowDisabled) return
                  onSyncModeChange(option.value)
                }}
                onKeyDown={(event) => {
                  if (rowDisabled) return
                  if (event.key === 'Enter' || event.key === ' ') {
                    event.preventDefault()
                    onSyncModeChange(option.value)
                  }
                }}
                className={cn(
                  'cursor-pointer border-b border-border last:border-b-0',
                  'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset',
                  rowDisabled && 'cursor-not-allowed opacity-50',
                  isSelected && 'bg-primary/5',
                )}
              >
                <TableCell className="px-6 py-3">
                  <div
                    className={cn(
                      'flex h-4 w-4 items-center justify-center rounded-full border',
                      isSelected
                        ? 'border-primary bg-primary'
                        : 'border-muted-foreground/40 bg-background',
                    )}
                  >
                    {isSelected ? (
                      <span className="h-1.5 w-1.5 rounded-full bg-primary-foreground" />
                    ) : null}
                  </div>
                </TableCell>
                <TableCell className="px-4 py-3 text-[13px] font-medium text-foreground">
                  {t(option.label)}
                </TableCell>
                <TableCell className="px-4 py-3">
                  <code className="font-mono text-[12px] text-muted-foreground">
                    {option.writeConcern}
                  </code>
                </TableCell>
                <TableCell className="px-6 py-3 text-[13px] text-muted-foreground">
                  {t(option.summary)}
                </TableCell>
              </TableRow>
            </DisabledReason>
          )
        })}
      </TableBody>
    </Table>
  )
}
