'use client'

import * as React from 'react'
import * as TooltipPrimitive from '@radix-ui/react-tooltip'

import { cn } from '@/lib/utils'
import { usePageDirection } from '@/lib/layout/page-direction'

function TooltipProvider({
  delayDuration = 0,
  ...props
}: React.ComponentProps<typeof TooltipPrimitive.Provider>) {
  return (
    <TooltipPrimitive.Provider
      data-slot="tooltip-provider"
      delayDuration={delayDuration}
      {...props}
    />
  )
}

export type TooltipProps = React.ComponentProps<
  typeof TooltipPrimitive.Root
> & { className?: string }

const Tooltip: React.FC<TooltipProps> = ({ className, ...props }) => {
  return (
    <TooltipProvider>
      <TooltipPrimitive.Root
        data-slot="tooltip"
        className={cn(className)}
        {...props}
      />
    </TooltipProvider>
  )
}

function TooltipTrigger({
  ...props
}: React.ComponentProps<typeof TooltipPrimitive.Trigger>) {
  return <TooltipPrimitive.Trigger data-slot="tooltip-trigger" {...props} />
}

function TooltipContent({
  className,
  sideOffset = 0,
  children,
  container,
  arrow = true,
  ...props
}: React.ComponentProps<typeof TooltipPrimitive.Content> & {
  container?: HTMLElement | null
  /** Translucent surfaces should drop the arrow; it can't blend with a blurred backdrop. */
  arrow?: boolean
}) {
  const pageDirection = usePageDirection()

  return (
    <TooltipPrimitive.Portal container={container}>
      <TooltipPrimitive.Content
        data-slot="tooltip-content"
        dir={pageDirection}
        sideOffset={sideOffset}
        // No animation once closed, not even an unfinished opening one: until
        // it ends, a closed tooltip is still the top dismissable layer, and an
        // Escape meant for the dialog beneath it closes nothing.
        className={cn(
          'bg-foreground text-background animate-in fade-in-0 zoom-in-95 data-[state=closed]:animate-none data-[side=bottom]:slide-in-from-top-2 data-[side=left]:slide-in-from-right-2 data-[side=right]:slide-in-from-left-2 data-[side=top]:slide-in-from-bottom-2 z-[120] w-fit origin-(--radix-tooltip-content-transform-origin) rounded-md px-3 py-1.5 text-xs text-balance',
          className,
        )}
        {...props}
      >
        {children}
        {arrow ? (
          <TooltipPrimitive.Arrow className="bg-foreground fill-foreground z-[120] size-2.5 translate-y-[calc(-50%_-_2px)] rotate-45 rounded-[2px]" />
        ) : null}
      </TooltipPrimitive.Content>
    </TooltipPrimitive.Portal>
  )
}

export {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
  type TooltipProps,
}
