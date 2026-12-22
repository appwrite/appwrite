import type { ComponentType, ReactNode } from 'react'
import { Search, X } from 'lucide-react'
import { RefreshButton } from '@/components/global/shared/RefreshButton'
import { Input } from '@/components/ui/input'
import { apiNavItemClassName } from '@/lib/api-explorer/nav-styles'
import { cn } from '@/lib/utils'

/**
 * Pane chrome shared by every Admin column, matching the partners workspace:
 * a 64px title row, then an optional toolbar row with search and filters.
 */
export const PANE_HEADER_CLASSNAME =
  'flex min-h-16 shrink-0 items-center justify-between gap-3 overflow-hidden border-b border-border px-4 py-4'

export const PANE_TITLE_CLASSNAME =
  'flex min-h-8 min-w-0 items-center truncate text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

export const PANE_BUTTON_CLASSNAME = 'h-8 cursor-pointer gap-1.5 px-2.5 text-[13px]'

export const GROUP_LABEL_CLASSNAME =
  'px-2 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground'

export function PaneTitleRow({
  title,
  children,
  className,
}: {
  title: ReactNode
  children?: ReactNode
  className?: string
}) {
  return (
    <div className={cn(PANE_HEADER_CLASSNAME, className)}>
      <h2 className={PANE_TITLE_CLASSNAME}>
        <span className="min-w-0 truncate">{title}</span>
      </h2>
      {children ? (
        <div className="ms-auto flex min-h-8 shrink-0 flex-nowrap items-center gap-2">
          {children}
        </div>
      ) : null}
    </div>
  )
}

/** Second header row: search first, filters after, refresh at the end. */
export function PaneToolbar({
  children,
  onReload,
  isReloading,
}: {
  children?: ReactNode
  onReload?: () => void
  isReloading?: boolean
}) {
  return (
    <div className="flex w-full min-w-0 shrink-0 flex-wrap items-center gap-2 border-b border-border px-4 py-3">
      {children}
      {onReload ? (
        <RefreshButton
          onClick={onReload}
          isRefreshing={isReloading}
          className="ms-auto h-8 w-8 shrink-0 cursor-pointer"
        />
      ) : null}
    </div>
  )
}

export function PaneSearch({
  value,
  onChange,
  placeholder,
  className,
  inputClassName,
  inputRef,
  onKeyDown,
  autoFocus,
  shortcut,
}: {
  value: string
  onChange: (value: string) => void
  placeholder: string
  className?: string
  /** For a box joined to the control before it. */
  inputClassName?: string
  inputRef?: React.Ref<HTMLInputElement>
  onKeyDown?: React.KeyboardEventHandler<HTMLInputElement>
  autoFocus?: boolean
  /** Key that focuses the box, shown while it is empty. */
  shortcut?: string
}) {
  return (
    <div className={cn('relative min-w-0 w-[16rem] max-w-full shrink', className)}>
      <Search className="pointer-events-none absolute start-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
      <Input
        ref={inputRef}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={onKeyDown}
        placeholder={placeholder}
        aria-label={placeholder}
        autoFocus={autoFocus}
        spellCheck={false}
        autoComplete="off"
        className={cn(
          'h-8 border-border bg-accent/50 ps-8 pe-8 text-[13px] text-foreground placeholder:text-muted-foreground focus:border-border focus:ring-0',
          inputClassName,
        )}
      />
      {value ? (
        <button
          type="button"
          onClick={() => onChange('')}
          className="absolute end-1.5 top-1/2 flex h-5 w-5 -translate-y-1/2 cursor-pointer items-center justify-center rounded text-muted-foreground hover:text-foreground"
          aria-label="Clear search"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      ) : shortcut ? (
        <kbd className="pointer-events-none absolute end-2 top-1/2 flex h-5 min-w-5 -translate-y-1/2 items-center justify-center rounded border border-border bg-background px-1 font-mono text-[11px] text-muted-foreground">
          {shortcut}
        </kbd>
      ) : null}
    </div>
  )
}

export function NavItem({
  icon: Icon,
  label,
  active,
  onClick,
  trailing,
  tone,
}: {
  icon: ComponentType<{ className?: string }>
  label: string
  active?: boolean
  onClick: () => void
  trailing?: ReactNode
  tone?: 'destructive'
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        'flex h-9 w-full cursor-pointer items-center gap-2.5 text-start',
        apiNavItemClassName(!!active),
        tone === 'destructive' &&
          !active &&
          'text-red-600 hover:text-red-600 dark:text-red-400 dark:hover:text-red-400',
      )}
    >
      <Icon className="h-3.5 w-3.5 shrink-0" />
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {trailing}
    </button>
  )
}

export function NavGroup({
  label,
  children,
  action,
}: {
  label: string
  children: ReactNode
  action?: ReactNode
}) {
  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-2">
        <p className={GROUP_LABEL_CLASSNAME}>{label}</p>
        {action}
      </div>
      <div className="space-y-0.5">{children}</div>
    </div>
  )
}

/**
 * Small count chip at the end of a nav item; `destructive` for counts that
 * need someone, such as open threats.
 */
export function CountChip({
  value,
  tone,
}: {
  value: number | undefined
  /** `emphasis`: work waiting on staff, in the brand tint the Console's
   *  toolbar counts use for the same (`ToolbarCountBadge`). */
  tone?: 'emphasis'
}) {
  if (!value) return null
  return (
    <span
      className={cn(
        'shrink-0 rounded-md px-1.5 py-0.5 text-[11px] tabular-nums',
        tone === 'emphasis'
          ? 'bg-primary/15 font-semibold text-primary'
          : 'bg-muted font-medium text-muted-foreground',
      )}
    >
      {value >= 5000 ? '5000+' : value}
    </span>
  )
}
