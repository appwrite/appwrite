import { useRef, useState, type PointerEvent, type ReactNode } from 'react'
import { Lock } from 'lucide-react'
import { Slider } from '@/components/ui/slider'
import { cn } from '@/lib/utils'
import {
  formatSpecificationMemory,
  isSpecificationAllowedInPlan,
  type SpecificationWithPlan,
} from '@/lib/specifications'
import { useT } from '@/lib/i18n/translate'

export type SliderSpecification = SpecificationWithPlan & {
  slug?: string
  cpus?: number
  memory?: number
}

type Row = { slug: string; cpus: number; memory: number; allowed: boolean }

type SpecificationSlidersProps = {
  /** Prefix for the slider labels, e.g. "Build" or "Runtime". */
  name: string
  specifications: SliderSpecification[]
  value: string
  onChange: (slug: string) => void
  /** Shown under the sliders while there is no message about a blocked size. */
  hint?: ReactNode
}

const unique = (values: number[]) => [...new Set(values)].sort((a, b) => a - b)

/**
 * CPU and memory sliders over a list of specifications. Each stop is a real
 * specification; stops the plan does not include are locked and spring back.
 * The memory stops are the same for every CPU, so a size never changes place.
 */
export function SpecificationSliders({
  name,
  specifications,
  value,
  onChange,
  hint,
}: SpecificationSlidersProps) {
  const t = useT()
  const [message, setMessage] = useState<string | null>(null)
  // Passing over a CPU with other memory sizes must not lose the chosen one.
  const wantedMemory = useRef<number | null>(null)

  const rows: Row[] = specifications
    .filter((s) => s.slug?.trim() && s.cpus != null && s.memory != null)
    .map((s) => ({
      slug: s.slug as string,
      cpus: Number(s.cpus),
      memory: Number(s.memory),
      allowed: isSpecificationAllowedInPlan(s),
    }))
  const current =
    rows.find((r) => r.slug === value) ?? rows.find((r) => r.allowed)
  if (!current) return null

  const allowed = rows.filter((r) => r.allowed)
  const cpus = unique(rows.map((r) => r.cpus))
  const memories = unique(rows.map((r) => r.memory))
  const rowFor = (memory: number) =>
    rows.find((r) => r.cpus === current.cpus && r.memory === memory)

  const pick = (row: Row) => {
    setMessage(null)
    if (row.slug !== value) onChange(row.slug)
  }

  const notInPlan = (size: string) =>
    setMessage(
      t('{size} is not included in your plan.').replace('{size}', size),
    )

  const pickCpu = (index: number) => {
    const wanted = wantedMemory.current ?? current.memory
    wantedMemory.current = wanted
    const [nearest] = allowed
      .filter((r) => r.cpus === cpus[index])
      .sort((a, b) => Math.abs(a.memory - wanted) - Math.abs(b.memory - wanted))
    pick(nearest)
  }

  const pickMemory = (index: number) => {
    const row = rowFor(memories[index])
    if (!row) return
    wantedMemory.current = row.memory
    pick(row)
  }

  const blockMemory = (index: number) => {
    const size = formatSpecificationMemory(memories[index]) ?? ''
    if (rowFor(memories[index])) return notInPlan(size)
    setMessage(
      t('{size} is not available with {cpu}.')
        .replace('{size}', size)
        .replace('{cpu}', `${current.cpus} vCPU`),
    )
  }

  const anyLocked = allowed.length < rows.length
  const cpuLimit = Math.max(...allowed.map((r) => r.cpus))
  const memoryLimit = Math.max(...allowed.map((r) => r.memory))

  return (
    <div className="space-y-5">
      <StopSlider
        label={t('CPU')}
        ariaLabel={`${name} CPU`}
        valueText={`${current.cpus} vCPU`}
        limitText={anyLocked ? `${cpuLimit} vCPU` : undefined}
        stops={cpus.map((cpu) => {
          const selectable = allowed.some((r) => r.cpus === cpu)
          return { label: String(cpu), selectable, locked: !selectable }
        })}
        index={cpus.indexOf(current.cpus)}
        onPick={pickCpu}
        onBlocked={(index) => notInPlan(`${cpus[index]} vCPU`)}
      />
      <StopSlider
        label={t('Memory')}
        ariaLabel={`${name} memory`}
        valueText={formatSpecificationMemory(current.memory)}
        limitText={
          anyLocked ? formatSpecificationMemory(memoryLimit) : undefined
        }
        stops={memories.map((memory) => ({
          label: formatSpecificationMemory(memory),
          selectable: rowFor(memory)?.allowed ?? false,
          locked: !allowed.some((r) => r.memory === memory),
        }))}
        index={memories.indexOf(current.memory)}
        onPick={pickMemory}
        onBlocked={blockMemory}
      />
      <p
        role="status"
        className="min-h-4 text-[12px] leading-4 text-muted-foreground"
      >
        {message ?? hint}
      </p>
    </div>
  )
}

type Stop = { label: string; selectable: boolean; locked: boolean }

/** How far, in stops, the handle can be pulled past the last usable stop. */
const MAX_PULL = 0.3
const DRAG_THRESHOLD_PX = 3

/** While dragged, the handle follows the pointer; released, it glides to its stop. */
function StopSlider({
  label,
  ariaLabel,
  valueText,
  limitText,
  stops,
  index,
  onPick,
  onBlocked,
}: {
  label: string
  ariaLabel: string
  valueText: string
  limitText?: string
  stops: Stop[]
  index: number
  onPick: (index: number) => void
  onBlocked: (index: number) => void
}) {
  const t = useT()
  const pressedAt = useRef<number | null>(null)
  const [position, setPosition] = useState<number | null>(null)
  const dragging = position !== null

  const last = stops.length - 1
  const usable = stops.flatMap((stop, i) => (stop.selectable ? [i] : []))
  const lowest = usable[0]
  const highest = usable[usable.length - 1]

  const drag = (raw: number) => {
    const over = raw > highest ? raw - highest : Math.min(raw - lowest, 0)
    const pull = Math.sign(over) * MAX_PULL * (1 - Math.exp(-Math.abs(over)))
    setPosition(over === 0 ? raw : (over > 0 ? highest : lowest) + pull)

    const nearest = usable.reduce((a, b) =>
      Math.abs(b - raw) < Math.abs(a - raw) ? b : a,
    )
    if (nearest !== index) onPick(nearest)
    const under = Math.round(raw)
    if (!stops[under].selectable) onBlocked(under)
    else if (nearest === index) onPick(index)
  }

  const change = (next: number) => {
    if (dragging) return drag(next)
    if (stops[next].selectable) return onPick(next)
    // Keys step over a size this CPU does not have; a click stays put.
    const beyond =
      pressedAt.current === null
        ? next > index
          ? usable.find((i) => i > next)
          : usable.filter((i) => i < next).pop()
        : undefined
    if (beyond === undefined) onBlocked(next)
    else onPick(beyond)
  }

  const move = (event: PointerEvent) => {
    if (pressedAt.current === null || dragging) return
    if (Math.abs(event.clientX - pressedAt.current) >= DRAG_THRESHOLD_PX)
      setPosition(index)
  }

  const release = () => {
    pressedAt.current = null
    setPosition(null)
  }

  return (
    <div className="space-y-2.5">
      <div className="flex items-baseline justify-between gap-3 text-[13px]">
        <span className="text-foreground">
          {label}: <span className="font-medium tabular-nums">{valueText}</span>
        </span>
        {limitText && (
          <span className="text-[12px] text-muted-foreground">
            {t('Plan limit')}: {limitText}
          </span>
        )}
      </div>
      {last > 0 ? (
        <>
          <div className="relative px-0.5">
            {highest < last && (
              <div
                aria-hidden
                className="pointer-events-none absolute top-1/2 right-0 z-10 h-1.5 -translate-y-1/2 rounded-r-full bg-[repeating-linear-gradient(135deg,var(--muted-foreground)_0_2px,transparent_2px_5px)] opacity-30 transition-[left] duration-200 ease-out motion-reduce:transition-none"
                style={{ left: `${((highest + 0.5) / last) * 100}%` }}
              />
            )}
            <Slider
              min={0}
              max={last}
              step={dragging ? 0.001 : 1}
              value={[position ?? index]}
              onValueChange={([next]) => change(next)}
              onPointerDown={(event) => {
                pressedAt.current = event.clientX
              }}
              onPointerMove={move}
              onLostPointerCapture={release}
              thumbLabel={ariaLabel}
              className={cn(
                dragging ? 'cursor-grabbing' : 'cursor-pointer',
                !dragging &&
                  '[&>span]:transition-[left] [&>span]:duration-200 [&>span]:ease-out motion-reduce:[&>span]:transition-none [&_[data-slot=slider-range]]:transition-[right] [&_[data-slot=slider-range]]:duration-200 [&_[data-slot=slider-range]]:ease-out motion-reduce:[&_[data-slot=slider-range]]:transition-none',
              )}
            />
          </div>
          <div className="flex justify-between text-[11px] text-muted-foreground tabular-nums">
            {stops.map((stop, i) => (
              <span
                key={stop.label}
                className={cn(
                  'inline-flex items-center gap-0.5 transition-[color,opacity] duration-200',
                  i === index && 'font-medium text-foreground',
                  !stop.selectable && 'opacity-50',
                )}
              >
                {stop.locked && <Lock aria-hidden className="h-2.5 w-2.5" />}
                {stop.label}
              </span>
            ))}
          </div>
        </>
      ) : null}
    </div>
  )
}
