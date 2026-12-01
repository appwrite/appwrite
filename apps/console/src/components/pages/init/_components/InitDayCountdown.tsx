import { useMemo } from 'react'
import {
  resolveInitDayRevealDate,
  type InitRevealSource,
} from '@/lib/init/dates'
import { useInitDayCountdown } from '@/lib/init/use-init-day-countdown'
import { cn } from '@/lib/utils'

interface InitDayCountdownProps {
  event: InitRevealSource
  dayNumber: number
  className?: string
  size?: 'sm' | 'md'
}

export function InitDayCountdown({
  event,
  dayNumber,
  className,
  size = 'md',
}: InitDayCountdownProps) {
  const unlockAt = useMemo(
    () => resolveInitDayRevealDate(event, dayNumber),
    [event, dayNumber],
  )
  const { label } = useInitDayCountdown(unlockAt)

  return (
    <p
      className={cn(
        'font-mono tabular-nums text-foreground',
        size === 'sm' ? 'text-[12px]' : 'text-[15px] font-semibold',
        className,
      )}
      aria-live="polite"
    >
      {label}
    </p>
  )
}
