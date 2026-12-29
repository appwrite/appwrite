import { Digits } from '@/components/global/shared/Dollars'
import { Eye, LogIn, MousePointerClick } from 'lucide-react'
import type { CSSProperties } from 'react'
import type { LucideIcon } from 'lucide-react'
import { InitialsAvatar } from '@/components/global/shared/InitialsAvatar'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { productBentoBrand, productBentoContainer, productBentoIdle } from './MockSyntax'

/** Thirty days of visitors: humans on top, bots and AI agents underneath. */
const HUMANS = [38, 42, 40, 47, 44, 51, 49, 55, 53, 58, 61, 57, 64, 62, 70, 67, 73, 78, 74, 81, 79, 86, 84, 90, 88, 95, 92, 99, 104, 110] as const
const AGENTS = [10, 11, 12, 11, 13, 14, 13, 15, 16, 15, 17, 18, 17, 19, 21, 20, 22, 24, 23, 25, 27, 26, 28, 30, 29, 31, 33, 32, 35, 37] as const

const CHART_W = 300
const CHART_H = 100
const MAX = 150

function toPath(values: readonly number[], base: readonly number[] | null) {
  const step = CHART_W / (values.length - 1)
  const top = values.map((value, index) => {
    const stacked = value + (base?.[index] ?? 0)
    return `${index * step},${CHART_H - (stacked / MAX) * CHART_H}`
  })
  return `M${top.join(' L')}`
}

function toArea(values: readonly number[], base: readonly number[] | null) {
  const step = CHART_W / (values.length - 1)
  const bottom = values
    .map((_, index) => {
      const stacked = base?.[index] ?? 0
      return `${index * step},${CHART_H - (stacked / MAX) * CHART_H}`
    })
    .reverse()
  return `${toPath(values, base)} L${bottom.join(' L')} Z`
}

/**
 * One signed-in visitor opened from the Users card: Analytics links events
 * from an Auth session to the person, so their pages and events read by name.
 */
type TimelineRow = {
  icon: LucideIcon
  action: string
  /** Page path or event name, shown as code. */
  target: string
  time: string
  color: string
}

const TIMELINE: TimelineRow[] = [
  { icon: LogIn, action: 'Signed in', target: 'Auth', time: '10:42', color: productBentoBrand.mint },
  { icon: Eye, action: 'Viewed', target: '/pricing', time: '10:43', color: productBentoBrand.purple },
  { icon: MousePointerClick, action: 'Event', target: 'plan_selected', time: '10:44', color: productBentoBrand.orange },
  { icon: MousePointerClick, action: 'Event', target: 'checkout_completed', time: '10:46', color: productBentoBrand.pink },
]

const SPLIT = [
  { label: 'Humans', share: 75, color: productBentoBrand.pink },
  { label: 'AI agents', share: 15, color: productBentoBrand.purple },
  { label: 'Bots', share: 10, color: productBentoBrand.orange },
] as const

/** Cookieless traffic for a site, and one signed-in user's pages and events, by name. */
export function AnalyticsProductVisual() {
  const t = useT()
  return (
    <div className="absolute inset-0 flex flex-col overflow-hidden">
      <div className={cn('flex h-full min-h-0 w-full flex-col', productBentoContainer.shell)}>
        <div className={cn(productBentoContainer.header, 'flex items-center gap-2 px-3 py-2')}>
          <p dir="ltr" className={cn('truncate font-mono text-[11px]', productBentoIdle.text)}>
            storefront.com
          </p>
          <span className="ms-auto shrink-0 rounded-md border border-border bg-background px-1.5 py-0.5 text-[10px] text-muted-foreground">
            {t('30 days')}
          </span>
        </div>

        <div className="flex min-h-0 flex-1">
          <div className="flex min-w-0 flex-1 flex-col p-3">
            <div className="flex items-end gap-3">
              <div>
                <p className="text-[10px] text-muted-foreground">{t('Visitors')}</p>
                <p dir="ltr" className="font-aeonik-pro text-[22px] leading-none tracking-tight text-foreground">
                  <Digits>48.2K</Digits>
                </p>
              </div>
              <div className="ms-auto flex flex-wrap justify-end gap-x-3 gap-y-1">
                {SPLIT.map((item) => (
                  <span key={item.label} className="flex items-center gap-1 text-[10px] text-muted-foreground">
                    <span
                      className="size-1.5 rounded-full bg-muted-foreground transition-colors duration-300 group-hover:bg-[var(--split-color)]"
                      style={{ '--split-color': item.color } as CSSProperties}
                    />
                    {t(item.label)}
                    <span dir="ltr" className="tabular-nums text-foreground/70">{item.share}%</span>
                  </span>
                ))}
              </div>
            </div>

            <svg
              viewBox={`0 0 ${CHART_W} ${CHART_H}`}
              preserveAspectRatio="none"
              className="mt-3 block min-h-[5rem] w-full flex-1"
              aria-hidden
            >
              <defs>
                <linearGradient id="home-board-analytics-humans" x1="0" x2="0" y1="0" y2="1">
                  <stop offset="0%" stopColor="var(--brand-cta)" stopOpacity="0.28" />
                  <stop offset="100%" stopColor="var(--brand-cta)" stopOpacity="0" />
                </linearGradient>
              </defs>
              <path
                d={toArea(AGENTS, null)}
                className="fill-muted-foreground/10 transition-[fill] duration-500 group-hover:fill-[#7C67FE]/20"
              />
              <path
                d={toArea(HUMANS, AGENTS)}
                fill="url(#home-board-analytics-humans)"
                className="opacity-30 transition-opacity duration-500 group-hover:opacity-100 motion-reduce:group-hover:opacity-30"
              />
              <path
                d={toPath(HUMANS, AGENTS)}
                fill="none"
                strokeWidth={1.75}
                vectorEffect="non-scaling-stroke"
                strokeLinejoin="round"
                className="stroke-muted-foreground transition-colors duration-300 group-hover:stroke-[var(--brand-cta)]"
              />
              <path
                d={toPath(AGENTS, null)}
                fill="none"
                strokeWidth={1.25}
                vectorEffect="non-scaling-stroke"
                strokeLinejoin="round"
                strokeDasharray="3 3"
                className="stroke-muted-foreground/60 transition-colors duration-300 group-hover:stroke-[#7C67FE]"
              />
            </svg>
          </div>

          <div className="hidden w-[44%] max-w-[16rem] shrink-0 flex-col border-s border-border sm:flex">
            <div className="flex items-center gap-2 border-b border-border px-2.5 py-2">
              <InitialsAvatar
                name="Happy Quinn"
                size="xs"
                className="transition-colors duration-300 group-hover:!bg-[var(--brand-cta)] group-hover:!text-white"
              />
              <div className="min-w-0">
                <p className={cn('truncate text-[11px] font-medium leading-tight', productBentoIdle.text)}>
                  Happy Quinn
                </p>
                <p className="truncate text-[9.5px] leading-tight text-muted-foreground">{t('Auth user')}</p>
              </div>
              <span className="ms-auto flex shrink-0 items-center gap-1 text-[9.5px] text-muted-foreground">
                <span className="size-1.5 rounded-full bg-muted-foreground transition-colors duration-300 group-hover:bg-emerald-500" />
                {t('online')}
              </span>
            </div>

            <ol className="relative space-y-2 px-2.5 py-2.5">
              <span className="absolute bottom-4 start-[19px] top-4 w-px bg-border" aria-hidden />
              {TIMELINE.map((row, index) => {
                const Icon = row.icon
                return (
                  <li
                    key={row.target}
                    className="relative flex items-center gap-2 opacity-60 transition-opacity duration-500 group-hover:opacity-100 motion-reduce:opacity-100"
                    style={{ transitionDelay: `${index * 140}ms`, '--row-color': row.color } as CSSProperties}
                  >
                    <span className="relative flex size-[18px] shrink-0 items-center justify-center rounded-full border border-border bg-background">
                      <Icon
                        className="size-2.5 text-muted-foreground transition-colors duration-300 group-hover:text-[var(--row-color)]"
                        aria-hidden
                      />
                    </span>
                    <p className="min-w-0 flex-1 truncate text-[10.5px] leading-tight text-muted-foreground">
                      {t(row.action)}{' '}
                      <span dir="ltr" className={cn('font-mono text-[10px]', productBentoIdle.text)}>
                        {row.target}
                      </span>
                    </p>
                    <span dir="ltr" className="shrink-0 font-mono text-[9px] tabular-nums text-muted-foreground/70">
                      {row.time}
                    </span>
                  </li>
                )
              })}
            </ol>
          </div>
        </div>

        <p className="shrink-0 border-t border-border px-3 py-1.5 text-[10px] text-muted-foreground">
          {t('No script to paste')} · {t('Signed-in users and AI agents, by name')}
        </p>
      </div>
    </div>
  )
}
