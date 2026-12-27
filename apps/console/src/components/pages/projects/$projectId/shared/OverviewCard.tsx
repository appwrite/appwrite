import type { ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'

type OverviewCardAction = { label: string } & (
  | { to: string; params: Record<string, string> }
  | { onClick: () => void; disabled?: boolean }
)

/** Card chrome of the overview pages: title row, body, link footer. */
export function OverviewCard({
  title,
  subtitle,
  headerAction,
  action,
  children,
}: {
  title: ReactNode
  subtitle: ReactNode
  /** Shown at the end of the title row, such as a badge or a button. */
  headerAction?: ReactNode
  /** The footer button: a link to where the details are, or an action. */
  action: OverviewCardAction
  children: ReactNode
}) {
  return (
    <div className="flex flex-col overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex h-16 items-center justify-between gap-3 px-6">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-5 text-foreground">
            {title}
          </h3>
          <p className="h-4 truncate text-[12px] leading-4 text-muted-foreground">
            {subtitle}
          </p>
        </div>
        {headerAction ? <div className="shrink-0">{headerAction}</div> : null}
      </div>
      <div className="flex flex-1 flex-col border-t border-border">
        {children}
      </div>
      <div className="flex h-[68px] items-center justify-end border-t border-border bg-muted/30 px-6">
        {'to' in action ? (
          <Button
            size="sm"
            variant="outline"
            className="h-9 text-[13px]"
            asChild
          >
            <Link to={action.to} params={action.params}>
              {action.label}
            </Link>
          </Button>
        ) : (
          <Button
            type="button"
            size="sm"
            variant="outline"
            className="h-9 text-[13px]"
            disabled={action.disabled}
            onClick={action.onClick}
          >
            {action.label}
          </Button>
        )}
      </div>
    </div>
  )
}
