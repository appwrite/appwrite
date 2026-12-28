import type { CSSProperties, ReactNode } from 'react'
import { cn } from '@/lib/utils'

/** Building blocks of the terminal design. Widths are in `ch` and heights in 24 px rows, like a real one. */

export type Tone = 'white' | 'dim' | 'pink' | 'purple' | 'mint' | 'orange'

const TEXT: Record<Tone, string> = {
  white: 'text-white',
  dim: 'text-[#7d7d86]',
  pink: 'text-[#fd5c89]',
  purple: 'text-[#a99dff]',
  mint: 'text-[#85dbd8]',
  orange: 'text-[#fe9567]',
}

/** The same colors for bars, which read `currentColor`. */
export function T({ tone, children }: { tone: Tone; children: ReactNode }) {
  return <span className={TEXT[tone]}>{children}</span>
}

/** A frame with its title set into the top line and an optional note into the bottom one. */
export function Frame({
  title,
  note,
  className,
  children,
}: {
  title: ReactNode
  note?: ReactNode
  className?: string
  children: ReactNode
}) {
  return (
    <div className={cn('relative border border-[#3d3d44]', className)}>
      <span className="absolute -top-3 left-[1.5ch] max-w-[calc(100%-3ch)] truncate bg-[#0f0f11] px-[1ch] text-white">
        {title}
      </span>
      {children}
      {note ? (
        <span className="absolute right-[1.5ch] -bottom-3 bg-[#0f0f11] px-[1ch] text-[#7d7d86]">
          {note}
        </span>
      ) : null}
    </div>
  )
}

export type Column = {
  label: string
  /** Width in characters. The last column takes what is left. */
  width: number
  /** The same on a phone, which fits about 40 of them. 0 leaves the column out. */
  narrow?: number
  /** Only where there is room for it. */
  wide?: boolean
  end?: boolean
}

function cell(column: Column, isLast: boolean) {
  return {
    className: cn(
      'truncate',
      isLast ? 'min-w-0 flex-1' : 'w-[var(--narrow)] shrink-0 sm:w-[var(--width)]',
      column.end && 'pe-[3ch] text-right',
      column.wide && 'max-lg:hidden',
      column.narrow === 0 && 'max-sm:hidden',
    ),
    style: {
      '--width': `${column.width}ch`,
      '--narrow': `${column.narrow ?? column.width}ch`,
    } as CSSProperties,
  }
}

export function Table({
  columns,
  rows,
  selected,
}: {
  columns: readonly Column[]
  rows: readonly (readonly ReactNode[])[]
  /** Index of the highlighted row. */
  selected?: number
}) {
  const last = columns.length - 1
  return (
    <div>
      <div className="flex text-[#7d7d86]">
        {columns.map((column, index) => (
          <span key={column.label || index} {...cell(column, index === last)}>
            {column.label}
          </span>
        ))}
      </div>
      {rows.map((row, position) => (
        <div
          key={position}
          className={cn(
            'relative flex',
            position === selected &&
              'text-white before:absolute before:inset-y-0 before:-inset-x-[1ch] before:-z-10 before:bg-white/[0.09]',
          )}
        >
          {row.map((value, index) => (
            <span key={index} {...cell(columns[index], index === last)}>
              {value}
            </span>
          ))}
        </div>
      ))}
    </div>
  )
}

/** A meter: filled cells on a dotted track, one cell per character. */
export function Meter({ value, tone, width }: { value: number; tone: Tone; width: number }) {
  return (
    <span
      className={cn('relative inline-block h-6 max-w-full align-top', TEXT[tone])}
      style={{ width: `${width}ch` }}
      aria-hidden
    >
      <span className="absolute inset-0 bg-[radial-gradient(circle,#4a4a52_1px,transparent_1.4px)] bg-[length:1ch_24px]" />
      <span
        className="absolute inset-y-[7px] left-0 bg-[#0f0f11]"
        style={{ width: `${Math.round(value * width)}ch` }}
      >
        <span className="absolute inset-0 bg-[repeating-linear-gradient(90deg,currentColor_0_calc(1ch-2px),transparent_calc(1ch-2px)_1ch)]" />
      </span>
    </span>
  )
}

/** A column chart. Every value is a stack of shares of `rows`, bottom first. */
export function Chart({
  values,
  tones,
  rows,
  className,
}: {
  values: readonly (readonly number[])[]
  tones: readonly Tone[]
  rows: number
  className?: string
}) {
  return (
    <div className={cn('flex gap-[3px]', className)} style={{ height: `${rows * 24}px` }} aria-hidden>
      {values.map((stack, index) => (
        <span key={index} className="flex flex-1 flex-col-reverse gap-[2px]">
          {stack.map((share, layer) => (
            <span
              key={layer}
              className={cn('shrink-0 bg-current', TEXT[tones[layer]])}
              style={{ height: `${share * 100}%` }}
            />
          ))}
        </span>
      ))}
    </div>
  )
}

const PHOTO = { sky: ['#4d3f86', '#6f4d93', '#97598f', '#c06a86', '#e2837c', '#f3a07c'], sun: '#ffe3c2', far: '#8a4a78', near: '#4b2553', lake: '#2a1636' }

function ridge(x: number, points: readonly (readonly [number, number])[]) {
  const next = points.findIndex(([at]) => at >= x)
  if (next <= 0) return points[0][1]
  const [x0, y0] = points[next - 1]
  const [x1, y1] = points[next]
  return y0 + ((x - x0) / (x1 - x0)) * (y1 - y0)
}

const FAR = [[0, 0.62], [0.16, 0.46], [0.28, 0.58], [0.46, 0.3], [0.62, 0.55], [0.76, 0.4], [0.9, 0.56], [1, 0.48]] as const
const NEAR = [[0, 0.74], [0.2, 0.62], [0.36, 0.74], [0.58, 0.56], [0.8, 0.72], [1, 0.64]] as const

function photoAt(x: number, y: number) {
  if (y > 0.84 + 0.03 * Math.sin(x * 9)) return PHOTO.lake
  if (y > ridge(x, NEAR)) return PHOTO.near
  if (y > ridge(x, FAR)) return PHOTO.far
  if (Math.hypot((x - 0.721) * 1.38, y - 0.25) < 0.088) return PHOTO.sun
  return PHOTO.sky[Math.min(PHOTO.sky.length - 1, Math.floor((y / 0.62) * PHOTO.sky.length))]
}

/** The sample photo the way a terminal shows one: two pixels per character. */
export function PixelPhoto({ columns, rows, className }: { columns: number; rows: number; className?: string }) {
  const runs: { x: number; y: number; width: number; color: string }[] = []
  for (let y = 0; y < rows * 2; y++) {
    for (let x = 0; x < columns; x++) {
      const color = photoAt((x + 0.5) / columns, (y + 0.5) / (rows * 2))
      const previous = runs[runs.length - 1]
      if (previous && previous.y === y && previous.color === color) previous.width++
      else runs.push({ x, y, width: 1, color })
    }
  }
  return (
    <svg
      viewBox={`0 0 ${columns} ${rows * 2}`}
      preserveAspectRatio="none"
      shapeRendering="crispEdges"
      className={cn('block', className)}
      aria-hidden
    >
      {runs.map((run) => (
        <rect
          key={`${run.x}-${run.y}`}
          x={run.x}
          y={run.y}
          width={run.width}
          height={1.02}
          fill={run.color}
        />
      ))}
    </svg>
  )
}
