import type { ReactNode } from 'react'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'

interface DisabledTooltipProps {
  /** Why the control is disabled. Without it the control renders as is. */
  tooltip?: string
  children: ReactNode
  className?: string
  /**
   * Classes of the tooltip itself. A fullscreen wizard sits above the default
   * tooltip layer, so a tooltip in one needs a higher `z-index`.
   */
  contentClassName?: string
}

/**
 * Explains a disabled control on hover. A disabled button takes no pointer
 * events, so the tooltip hangs on a wrapper around it.
 */
export function DisabledTooltip({
  tooltip,
  children,
  className,
  contentClassName,
}: DisabledTooltipProps) {
  if (!tooltip) return <>{children}</>

  return (
    <TooltipProvider delayDuration={0}>
      <Tooltip>
        <TooltipTrigger asChild>
          <div className={className ?? 'inline-flex'}>{children}</div>
        </TooltipTrigger>
        <TooltipContent side="bottom" className={contentClassName}>
          <p>{tooltip}</p>
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  )
}
