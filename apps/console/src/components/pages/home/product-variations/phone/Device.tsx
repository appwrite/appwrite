import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

/** The phone's inner size. Every screen is drawn for it. */
export const SCREEN = { width: 272, height: 582 }

/** A picture from the shop's one mountain, cut for the phone. */
export function Picture({ name, className }: { name: string; className?: string }) {
  return (
    <img
      src={`/images/home/product-phone/${name}.webp`}
      alt=""
      decoding="sync"
      className={cn('block object-cover', className)}
    />
  )
}

function StatusBar({ time, className }: { time: string; className?: string }) {
  return (
    <div
      className={cn(
        'absolute inset-x-0 top-0 z-20 flex h-11 items-center justify-between ps-7 pe-6 pt-1 text-[13px] font-semibold tabular-nums',
        className,
      )}
    >
      {time}
      <svg viewBox="0 0 62 12" className="h-[11px] w-auto" fill="currentColor">
        <path d="M0 8.4h3V12H0zM4.6 6h3v6h-3zM9.2 3.2h3V12h-3zM13.8 0h3v12h-3z" />
        <path
          d="M21.6 4.4a9.6 9.6 0 0 1 12.8 0M24 7.2a6 6 0 0 1 8 0M26.4 9.9a2.4 2.4 0 0 1 3.2 0"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
        <rect x="38.6" y=".6" width="20" height="10.8" rx="3.2" fill="none" stroke="currentColor" opacity=".5" />
        <rect x="40.4" y="2.4" width="14" height="7.2" rx="1.7" />
        <path d="M60 4v4a2.2 2.2 0 0 0 0-4z" opacity=".5" />
      </svg>
    </div>
  )
}

/** One screen: the status bar, the home indicator, and what the app draws between them. */
export function Screen({
  time = '9:41',
  bar,
  className,
  children,
}: {
  time?: string
  /** The status bar's color, when it isn't the screen's text color. */
  bar?: string
  className?: string
  children: ReactNode
}) {
  return (
    <div className={cn('relative flex h-full w-full flex-col overflow-hidden', className)}>
      <StatusBar time={time} className={bar} />
      {children}
      <span className={cn('absolute bottom-2 left-1/2 z-20 h-1 w-24 -translate-x-1/2 rounded-full bg-current', bar)} />
    </div>
  )
}

/** The hardware around a screen. */
export function Device({ children }: { children: ReactNode }) {
  return (
    <div
      dir="ltr"
      className="relative rounded-[3rem] bg-[#0a0a0b] p-2 text-start shadow-[0_0_0_1px_#3b3b40,0_0_0_3px_#1b1b1e,0_0_0_4px_#4a4a50,0_36px_70px_-18px_rgb(0_0_0/0.55)]"
      style={{ width: SCREEN.width + 16, height: SCREEN.height + 16 }}
    >
      <div className="relative h-full w-full overflow-hidden rounded-[2.5rem] bg-black">{children}</div>
      <span className="absolute top-[17px] left-1/2 z-30 h-[23px] w-[78px] -translate-x-1/2 rounded-full bg-black" />
    </div>
  )
}
