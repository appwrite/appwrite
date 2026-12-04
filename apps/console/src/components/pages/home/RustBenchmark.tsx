'use client'

import { RotateCcw } from 'lucide-react'
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
} from 'react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { SpriteIcon } from '@/components/ui/sprite-icon'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useI18n } from '@/lib/i18n'
import { useT } from '@/lib/i18n/translate'
import {
  getRustBenchmarkCount,
  getRustBenchmarkMultiplier,
  getRustBenchmarkProgress,
  getRustBenchmarkReach,
  RUST_BENCHMARK,
  RUST_BENCHMARK_RUN_MS,
  type RustBenchmarkScenario,
} from '@/lib/marketing/rust-benchmark'
import { cn } from '@/lib/utils'

/** How long a finished run stays up before the next scenario starts. */
const HOLD_MS = 4600
/** The first run starts this long after the benchmark is ready and on screen. */
const FIRST_RUN_DELAY_MS = 350

const PLATFORMS = [
  { id: 'appwrite', name: 'Appwrite' },
  { id: 'supabase', name: 'Supabase' },
] as const

type PlatformId = (typeof PLATFORMS)[number]['id']

type LaneElements = {
  lane: HTMLDivElement | null
  /** The bar at the head of the meter. */
  front: HTMLSpanElement | null
  count: HTMLSpanElement | null
}

/**
 * The hero benchmark: Appwrite and Supabase serve the same workload for one
 * second, replayed in real time. Each meter advances at its platform's rate,
 * so the faster one crosses its lane while the other covers its share, and
 * the counters stop on requests per second. It plays through the scenarios
 * while it is on screen until the visitor picks one, and shows the finished
 * run when reduced motion is asked for. Every figure is also in a table for
 * screen readers, which is all that shows without scripting.
 */
export function RustBenchmark({
  ready = true,
  onFinish,
}: {
  /** The first run waits for this. */
  ready?: boolean
  /** Called as each run ends, with where Appwrite's meter stopped in the viewport and its lead over Supabase. */
  onFinish?: (clientX: number, clientY: number, multiplier: number) => void
}) {
  const t = useT()
  const { language } = useI18n()
  const scenarios = RUST_BENCHMARK.scenarios
  const [scenarioId, setScenarioId] = useState(scenarios[0].id)
  const scenario =
    scenarios.find((item) => item.id === scenarioId) ?? scenarios[0]
  /** `idle` until the first run: empty meters, as the server renders them. */
  const [phase, setPhase] = useState<'idle' | 'running' | 'done'>('idle')
  const [runId, setRunId] = useState(0)

  const rootRef = useRef<HTMLDivElement>(null)
  const clockRef = useRef<HTMLSpanElement>(null)
  const lanesRef = useRef<Record<PlatformId, LaneElements>>({
    appwrite: { lane: null, front: null, count: null },
    supabase: { lane: null, front: null, count: null },
  })
  const autoplayRef = useRef(true)
  const startedRef = useRef(false)
  /** Whether the benchmark is on screen in a visible tab. */
  const watchedRef = useRef(false)
  /** Autoplay reached a hold nobody was watching and waits for them to return. */
  const waitingRef = useRef(false)
  const onFinishRef = useRef(onFinish)
  onFinishRef.current = onFinish

  const formatNumber = useCallback(
    (value: number, fractionDigits = 0) =>
      new Intl.NumberFormat(language, {
        minimumFractionDigits: fractionDigits,
        maximumFractionDigits: fractionDigits,
      }).format(value),
    [language],
  )

  /** Writes a moment of the run straight to the page, with no render per frame. */
  const paint = useCallback(
    (current: RustBenchmarkScenario, elapsedMs: number) => {
      const progress = getRustBenchmarkProgress(elapsedMs)
      for (const { id } of PLATFORMS) {
        const { lane, count } = lanesRef.current[id]
        lane?.style.setProperty(
          '--reach',
          String(progress * getRustBenchmarkReach(current, id)),
        )
        if (count) {
          count.textContent = formatNumber(
            getRustBenchmarkCount(current[id], elapsedMs),
          )
        }
      }
      if (clockRef.current) {
        clockRef.current.textContent = formatNumber(
          (progress * RUST_BENCHMARK_RUN_MS) / 1000,
          2,
        )
      }
    },
    [formatNumber],
  )

  /** Autoplay: runs the scenario after the one on screen. */
  const advanceRef = useRef(() => {})
  advanceRef.current = () => {
    const index = scenarios.findIndex((item) => item.id === scenario.id)
    setScenarioId(scenarios[(index + 1) % scenarios.length].id)
    setRunId((id) => id + 1)
  }

  // Runs the scenario on screen, then moves to the next one while autoplay is on.
  useEffect(() => {
    if (runId === 0) return
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      paint(scenario, RUST_BENCHMARK_RUN_MS)
      setPhase('done')
      return
    }

    let frame = 0
    let hold: ReturnType<typeof setTimeout> | undefined
    const startedAt = performance.now()
    setPhase('running')
    paint(scenario, 0)

    const tick = (now: number) => {
      const elapsedMs = now - startedAt
      paint(scenario, elapsedMs)
      if (elapsedMs < RUST_BENCHMARK_RUN_MS) {
        frame = requestAnimationFrame(tick)
        return
      }
      setPhase('done')
      const front = lanesRef.current.appwrite.front?.getBoundingClientRect()
      if (front) {
        onFinishRef.current?.(
          front.left + front.width / 2,
          front.top + front.height / 2,
          getRustBenchmarkMultiplier(scenario),
        )
      }
      hold = setTimeout(() => {
        if (!autoplayRef.current) return
        if (!watchedRef.current) {
          waitingRef.current = true
          return
        }
        advanceRef.current()
      }, HOLD_MS)
    }
    frame = requestAnimationFrame(tick)

    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(hold)
    }
    // A run belongs to its `runId`: the scenario is the one picked with it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [runId])

  // The first run starts once the benchmark is ready and on screen, and
  // autoplay rests while it is scrolled away or the tab is hidden.
  useEffect(() => {
    const root = rootRef.current
    if (!ready || !root || typeof IntersectionObserver === 'undefined') return
    let first: ReturnType<typeof setTimeout> | undefined
    let onScreen = false
    const update = () => {
      watchedRef.current = onScreen && !document.hidden
      if (!watchedRef.current) return
      if (!startedRef.current) {
        startedRef.current = true
        first = setTimeout(
          () => setRunId((current) => current || 1),
          FIRST_RUN_DELAY_MS,
        )
      } else if (waitingRef.current && autoplayRef.current) {
        waitingRef.current = false
        advanceRef.current()
      }
    }
    const observer = new IntersectionObserver(
      ([entry]) => {
        onScreen = entry?.isIntersecting ?? false
        update()
      },
      { threshold: 0.5 },
    )
    observer.observe(root)
    document.addEventListener('visibilitychange', update)
    return () => {
      observer.disconnect()
      document.removeEventListener('visibilitychange', update)
      clearTimeout(first)
    }
  }, [ready])

  const select = (id: RustBenchmarkScenario['id']) => {
    autoplayRef.current = false
    setScenarioId(id)
    setRunId((current) => current + 1)
  }

  const replay = () => {
    autoplayRef.current = false
    setRunId((current) => current + 1)
  }

  const describe = (platform: PlatformId, item: RustBenchmarkScenario) =>
    `${formatNumber(item[platform].requestsPerSecond)} ${t('requests per second')}, ${t(
      'p99 {latency} ms',
    ).replace('{latency}', formatNumber(item[platform].p99Ms))}`

  // The translation places the figure; it is set apart from the words around it.
  const [verdictLead, verdictTail = ''] = t(
    '{multiplier} more requests in the same second',
  ).split('{multiplier}')

  return (
    <div className="relative z-[1] mx-auto mt-9 w-full max-w-[54rem] px-4 sm:px-6">
      <div
        ref={rootRef}
        data-phase={phase}
        data-spark-surface
        className="rust-bench relative overflow-hidden rounded-2xl border border-border bg-background/85 text-start shadow-[0_1px_2px_rgba(0,0,0,0.04),0_24px_48px_-28px_rgba(0,0,0,0.25)] backdrop-blur-sm dark:shadow-[inset_0_1px_0_0_color-mix(in_srgb,var(--foreground)_6%,transparent),0_24px_60px_-30px_rgba(0,0,0,0.9)]"
      >
        <div className="rust-bench-run">
          <div className="flex items-center justify-between gap-3 border-b border-border px-2.5 py-2 sm:px-3">
            <div
              role="group"
              aria-label={t('Benchmark scenario')}
              className="-mx-0.5 flex min-w-0 items-center gap-0.5 overflow-x-auto px-0.5 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
            >
              {scenarios.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  aria-pressed={item.id === scenario.id}
                  onClick={() => select(item.id)}
                  {...analyticsAttrs('home-benchmark-scenario')}
                  className={cn(
                    'h-7 shrink-0 rounded-md px-2 text-[12px] font-medium whitespace-nowrap transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring/60 sm:px-2.5',
                    item.id === scenario.id
                      ? 'bg-foreground/[0.07] text-foreground'
                      : 'text-muted-foreground hover:text-foreground',
                  )}
                >
                  {t(item.label)}
                </button>
              ))}
            </div>
            <div className="flex shrink-0 items-center gap-1.5">
              <span
                className="force-ltr hidden font-mono text-[11px] text-muted-foreground tabular-nums sm:inline"
                aria-hidden
              >
                <span ref={clockRef}>{formatNumber(0, 2)}</span> s
              </span>
              <button
                type="button"
                onClick={replay}
                aria-label={t('Replay')}
                {...analyticsAttrs('home-benchmark-replay')}
                className="flex size-7 items-center justify-center rounded-md text-muted-foreground transition-colors outline-none hover:bg-foreground/[0.07] hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60"
              >
                <SpriteIcon icon={RotateCcw} className="size-3.5" />
              </button>
            </div>
          </div>

          <div
            className="grid gap-3.5 px-4 py-4 sm:gap-3 sm:px-5 sm:py-5"
            aria-hidden
          >
            {PLATFORMS.map(({ id, name }) => (
              <div
                key={id}
                className="grid grid-cols-[1fr_auto] items-center gap-x-4 gap-y-1.5 sm:grid-cols-[5.25rem_minmax(0,1fr)_9.5rem]"
              >
                <span
                  className={cn(
                    'text-[13px] font-medium',
                    id === 'appwrite'
                      ? 'text-foreground'
                      : 'text-muted-foreground',
                  )}
                >
                  {name}
                </span>
                <div
                  ref={(node) => {
                    lanesRef.current[id].lane = node
                  }}
                  data-platform={id}
                  className="rust-bench-lane force-ltr col-span-2 row-start-2 sm:col-span-1 sm:row-start-auto"
                  style={{ '--reach': 0 } as CSSProperties}
                >
                  <span className="rust-bench-lit" />
                  <span
                    ref={(node) => {
                      lanesRef.current[id].front = node
                    }}
                    className="rust-bench-front"
                  />
                </div>
                <span className="flex flex-col items-end gap-1 text-end">
                  <span className="flex items-baseline gap-1.5">
                    <span
                      ref={(node) => {
                        lanesRef.current[id].count = node
                      }}
                      className={cn(
                        'font-aeonik-pro text-[19px] leading-none tabular-nums sm:text-[21px]',
                        id === 'appwrite'
                          ? 'text-foreground'
                          : 'text-muted-foreground',
                      )}
                    >
                      {formatNumber(0)}
                    </span>
                    <span className="text-[11px] text-muted-foreground">
                      {t('req/s')}
                    </span>
                  </span>
                  <span className="rust-bench-latency text-[11px] leading-none text-muted-foreground tabular-nums">
                    {t('p99 {latency} ms').replace(
                      '{latency}',
                      formatNumber(scenario[id].p99Ms),
                    )}
                  </span>
                </span>
              </div>
            ))}
          </div>
        </div>

        <table className="rust-bench-table sr-only">
          <caption>{t('Requests served in one second')}</caption>
          <thead>
            <tr>
              <th scope="col">{t('Benchmark scenario')}</th>
              {PLATFORMS.map(({ id, name }) => (
                <th key={id} scope="col">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {scenarios.map((item) => (
              <tr key={item.id}>
                <th scope="row">{t(item.label)}</th>
                {PLATFORMS.map(({ id }) => (
                  <td key={id}>{describe(id, item)}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>

        <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-t border-border px-4 py-2.5 text-[12px] text-muted-foreground sm:px-5">
          <p className="rust-bench-verdict">
            {verdictLead}
            <span className="force-ltr font-aeonik-pro text-[15px] leading-none text-[var(--rust-ink)] tabular-nums">
              {formatNumber(getRustBenchmarkMultiplier(scenario), 1)}×
            </span>
            {verdictTail}
          </p>
          {RUST_BENCHMARK.status === 'measured' ? (
            <p>
              {t(RUST_BENCHMARK.environment)}
              {' · '}
              <MarketingSiteLink
                href={RUST_BENCHMARK.methodHref}
                className="text-foreground underline-offset-4 hover:underline"
              >
                {t('How we measured')}
              </MarketingSiteLink>
            </p>
          ) : (
            <p>{t('Sample figures, not a measurement')}</p>
          )}
        </div>
      </div>
    </div>
  )
}
