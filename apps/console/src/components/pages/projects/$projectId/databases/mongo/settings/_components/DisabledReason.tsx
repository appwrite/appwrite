import type { ReactNode } from 'react'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { cn } from '@/lib/utils'

/**
 * Wraps a control so its disabled state explains itself on hover. Disabled
 * buttons swallow pointer events, so the tooltip listens on a wrapper. Pass
 * `asChild` for an element that still takes pointer events, such as a table
 * row, so the tooltip listens on it without a wrapper.
 */
export function DisabledReason({
  reason,
  className,
  asChild = false,
  children,
}: {
  reason?: string | null
  className?: string
  asChild?: boolean
  children: ReactNode
}) {
  if (!reason) return <>{children}</>
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        {asChild ? (
          children
        ) : (
          <span className={cn('inline-flex', className)}>{children}</span>
        )}
      </TooltipTrigger>
      <TooltipContent className="max-w-xs">
        <p className="text-xs">{reason}</p>
      </TooltipContent>
    </Tooltip>
  )
}
