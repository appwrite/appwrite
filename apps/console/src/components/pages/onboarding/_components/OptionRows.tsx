import type { ReactNode } from 'react'
import { Check } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import type { OnboardingOption } from '@/lib/onboarding/options'

type OptionRowsProps = {
  options: readonly OnboardingOption[]
  value: string | null
  onChange: (id: string) => void
  /** Accessible name for the radio group. */
  label: string
  /** Extra content under the selected row (a prompt box, a detail input). */
  renderExpanded?: (option: OnboardingOption) => ReactNode
  /** Content at the end of the selected row, before the check. */
  renderInline?: (option: OnboardingOption) => ReactNode
}

/** Rows and chips before any answer, once answered, and the chosen ones. */
type OptionState = 'idle' | 'muted' | 'selected'

const ROW_ICON_CLASS: Record<OptionState, string> = {
  idle: 'text-muted-foreground',
  muted:
    'text-muted-foreground/80 group-hover:text-muted-foreground dark:text-muted-foreground/50 dark:group-hover:text-muted-foreground',
  selected: 'text-[var(--brand-cta)]',
}

const ROW_LABEL_CLASS: Record<OptionState, string> = {
  idle: 'text-foreground/80 group-hover:text-foreground',
  muted:
    'text-muted-foreground group-hover:text-foreground dark:text-muted-foreground/70 dark:group-hover:text-foreground',
  selected: 'text-foreground',
}

const CHIP_CLASS: Record<OptionState, string> = {
  idle: 'border-border text-foreground/80 hover:bg-muted/50 hover:text-foreground',
  muted:
    'border-border text-muted-foreground hover:bg-muted/50 hover:text-foreground dark:text-muted-foreground/70 dark:hover:text-foreground',
  selected:
    'border-[color-mix(in_oklch,var(--brand-cta)_55%,transparent)] bg-[color-mix(in_oklch,var(--brand-cta)_7%,transparent)] text-foreground',
}

/**
 * Single-choice list with hairline separators. Once a row is chosen it turns
 * full contrast, tints its icon with the brand color and shows a check, and
 * the others mute; it may expand to ask a follow-up question.
 */
export function OptionRows({
  options,
  value,
  onChange,
  label,
  renderExpanded,
  renderInline,
}: OptionRowsProps) {
  const t = useT()
  const answered = options.some((option) => option.id === value)
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="divide-y divide-border"
    >
      {options.map((option) => {
        const selected = option.id === value
        const state: OptionState = selected
          ? 'selected'
          : answered
            ? 'muted'
            : 'idle'
        const Icon = option.icon
        const expanded = selected ? renderExpanded?.(option) : null
        const inline = selected ? renderInline?.(option) : null
        return (
          <div
            key={option.id}
            className={cn(
              'group transition-colors',
              !selected && 'hover:bg-muted/25',
            )}
          >
            <div className="flex min-h-[52px] items-center gap-3 px-3">
              <button
                type="button"
                role="radio"
                aria-checked={selected}
                onClick={() => onChange(option.id)}
                className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 self-stretch py-3 text-start outline-none focus-visible:ring-2 focus-visible:ring-ring/50 rounded-sm"
              >
                <Icon
                  className={cn(
                    'h-[18px] w-[18px] shrink-0 transition-colors',
                    ROW_ICON_CLASS[state],
                  )}
                />
                <span
                  className={cn(
                    'min-w-0 truncate text-[14px] transition-colors',
                    ROW_LABEL_CLASS[state],
                  )}
                >
                  {t(option.label)}
                </span>
              </button>
              {inline}
              {selected ? (
                <Check
                  className="h-4 w-4 shrink-0 text-[var(--brand-cta)]"
                  aria-hidden
                />
              ) : null}
            </div>
            {expanded ? (
              <div className="px-3 pb-4 ps-[42px]">{expanded}</div>
            ) : null}
          </div>
        )
      })}
    </div>
  )
}

type OptionChipsProps = {
  options: readonly OnboardingOption[]
  value: readonly string[]
  onToggle: (id: string) => void
  label: string
}

/** Multiple-choice pills ("pick all that apply"); the rest mute once one is picked. */
export function OptionChips({
  options,
  value,
  onToggle,
  label,
}: OptionChipsProps) {
  const t = useT()
  const answered = value.length > 0
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-2">
      {options.map((option) => {
        const selected = value.includes(option.id)
        const state: OptionState = selected
          ? 'selected'
          : answered
            ? 'muted'
            : 'idle'
        const Icon = option.icon
        return (
          <button
            key={option.id}
            type="button"
            aria-pressed={selected}
            onClick={() => onToggle(option.id)}
            className={cn(
              'inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-3 py-1.5 text-[13px] transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring/50',
              CHIP_CLASS[state],
            )}
          >
            {selected ? (
              <Check className="h-3.5 w-3.5 text-[var(--brand-cta)]" />
            ) : (
              <Icon className="h-3.5 w-3.5 text-muted-foreground" />
            )}
            {t(option.label)}
          </button>
        )
      })}
    </div>
  )
}
