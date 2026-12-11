import { useState } from 'react'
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
}

/**
 * CPU and memory sliders over a list of specifications. Each stop is a real
 * specification; stops the plan does not include are locked and snap back.
 */
export function SpecificationSliders({
  name,
  specifications,
  value,
  onChange,
}: SpecificationSlidersProps) {
  const t = useT()
  const [blocked, setBlocked] = useState<string | null>(null)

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

  const cpus = [...new Set(rows.map((r) => r.cpus))].sort((a, b) => a - b)
  const cpuAllowed = (cpu: number) =>
    rows.some((r) => r.cpus === cpu && r.allowed)
  const memories = rows
    .filter((r) => r.cpus === current.cpus)
    .sort((a, b) => a.memory - b.memory)

  const pick = (row: Row) => {
    setBlocked(null)
    if (row.slug !== value) onChange(row.slug)
  }

  const chooseCpu = (index: number) => {
    const cpu = cpus[index]
    if (cpu === current.cpus) return
    if (!cpuAllowed(cpu)) {
      setBlocked(`${cpu} vCPU`)
      return
    }
    const options = rows.filter((r) => r.cpus === cpu && r.allowed)
    pick(options.find((r) => r.memory === current.memory) ?? options[0])
  }

  const chooseMemory = (index: number) => {
    const row = memories[index]
    if (row.slug === current.slug) return
    if (!row.allowed) {
      setBlocked(formatSpecificationMemory(row.memory))
      return
    }
    pick(row)
  }

  const allowedCpus = cpus.filter(cpuAllowed)
  const cpuLimit = allowedCpus[allowedCpus.length - 1]
  const allowedMemories = rows.filter((r) => r.allowed).map((r) => r.memory)
  const memoryLimit = Math.max(...allowedMemories)
  const anyLocked = rows.some((r) => !r.allowed)

  return (
    <div className="space-y-5">
      <StopSlider
        label={t('CPU')}
        ariaLabel={`${name} CPU`}
        valueText={`${current.cpus} vCPU`}
        limitText={anyLocked ? `${cpuLimit} vCPU` : undefined}
        stops={cpus.map((cpu) => ({
          label: String(cpu),
          locked: !cpuAllowed(cpu),
        }))}
        index={cpus.indexOf(current.cpus)}
        onIndexChange={chooseCpu}
      />
      <StopSlider
        label={t('Memory')}
        ariaLabel={`${name} memory`}
        valueText={formatSpecificationMemory(current.memory)}
        limitText={
          anyLocked ? formatSpecificationMemory(memoryLimit) : undefined
        }
        stops={memories.map((r) => ({
          label: formatSpecificationMemory(r.memory),
          locked: !r.allowed,
        }))}
        index={memories.findIndex((r) => r.slug === current.slug)}
        onIndexChange={chooseMemory}
      />
      {blocked && (
        <p role="status" className="text-[12px] text-muted-foreground">
          {t('{size} is not included in your plan.').replace('{size}', blocked)}
        </p>
      )}
    </div>
  )
}

function StopSlider({
  label,
  ariaLabel,
  valueText,
  limitText,
  stops,
  index,
  onIndexChange,
}: {
  label: string
  ariaLabel: string
  valueText: string
  limitText?: string
  stops: { label: string; locked: boolean }[]
  index: number
  onIndexChange: (index: number) => void
}) {
  const t = useT()
  const last = stops.length - 1
  const firstLocked = stops.findIndex((s) => s.locked)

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
            {firstLocked > 0 && (
              <div
                aria-hidden
                className="pointer-events-none absolute top-1/2 right-0 z-10 h-1.5 -translate-y-1/2 rounded-r-full bg-[repeating-linear-gradient(135deg,var(--muted-foreground)_0_2px,transparent_2px_5px)] opacity-30"
                style={{ left: `${((firstLocked - 0.5) / last) * 100}%` }}
              />
            )}
            <Slider
              min={0}
              max={last}
              step={1}
              value={[index]}
              onValueChange={([next]) => onIndexChange(next)}
              thumbLabel={ariaLabel}
            />
          </div>
          <div className="flex justify-between text-[11px] text-muted-foreground tabular-nums">
            {stops.map((stop, i) => (
              <span
                key={`${stop.label}-${i}`}
                className={cn(
                  'inline-flex items-center gap-0.5',
                  i === index && 'font-medium text-foreground',
                  stop.locked && 'opacity-60',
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
