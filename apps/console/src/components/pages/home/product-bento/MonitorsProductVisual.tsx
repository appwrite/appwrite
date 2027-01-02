import { Digits } from '@/components/global/shared/Dollars'
import { Bell, Gauge, Mail, Webhook } from 'lucide-react'
import { ArtAppwriteMark } from '@/components/pages/products/_components/ArtParts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { productBentoContainer, productBentoIdle } from './MockSyntax'

/** Daily egress for a week; the last day crosses the 5 GB threshold. */
const POINTS = [1.6, 2.1, 1.9, 2.8, 2.4, 3.6, 6.2] as const
const THRESHOLD = 5
const MAX = 7

const CHART_W = 200
const CHART_H = 64

function toY(value: number) {
  return CHART_H - (value / MAX) * CHART_H
}

const LINE = POINTS.map(
  (value, index) => `${(index / (POINTS.length - 1)) * CHART_W},${toY(value)}`,
).join(' ')

const DELIVERIES = [
  { icon: Mail, label: 'Email' },
  { icon: Bell, label: 'Console' },
  { icon: Webhook, label: 'Webhook' },
] as const

/**
 * A usage monitor firing when egress crosses its threshold, and where the
 * alert goes: a push on your phone through Beep, plus email, Console and webhooks.
 */
export function MonitorsProductVisual() {
  const t = useT()
  return (
    <div className="absolute inset-0 flex flex-col overflow-hidden">
      <div className={cn('flex h-full min-h-0 w-full flex-col', productBentoContainer.shell)}>
        <div className={cn(productBentoContainer.header, 'flex items-center gap-2 px-3 py-2')}>
          <Gauge className={cn('size-3.5 shrink-0', productBentoIdle.brandIcon)} aria-hidden />
          <div className="min-w-0">
            <p className={cn('truncate text-[11px] font-medium', productBentoIdle.text)}>
              {t('Egress spike')}
            </p>
            <p dir="ltr" className="truncate font-mono text-[9px] text-muted-foreground">
              storefront-prod
            </p>
          </div>
          <span className="ms-auto grid shrink-0 text-[10px] font-medium">
            <span className="justify-self-end whitespace-nowrap rounded-full border border-border bg-background px-1.5 py-0.5 text-muted-foreground transition-opacity delay-700 duration-300 [grid-area:1/1] group-hover:opacity-0 motion-reduce:group-hover:opacity-100">
              {t('OK')}
            </span>
            <span className="justify-self-end whitespace-nowrap rounded-full border border-transparent bg-rose-500/12 px-1.5 py-0.5 text-rose-600 opacity-0 transition-opacity delay-700 duration-300 [grid-area:1/1] group-hover:opacity-100 motion-reduce:hidden dark:text-rose-400">
              {t('Firing')}
            </span>
          </span>
        </div>

        <div className="px-3 pt-3">
          <div className="relative">
            <svg
              viewBox={`0 0 ${CHART_W} ${CHART_H}`}
              preserveAspectRatio="none"
              className="block h-16 w-full overflow-visible"
              aria-hidden
            >
              <line
                x1={0}
                x2={CHART_W}
                y1={toY(THRESHOLD)}
                y2={toY(THRESHOLD)}
                strokeDasharray="4 3"
                vectorEffect="non-scaling-stroke"
                className="stroke-muted-foreground/50 transition-colors duration-300 group-hover:stroke-rose-500/70"
              />
              <polyline
                points={LINE}
                fill="none"
                strokeWidth={1.75}
                strokeLinejoin="round"
                strokeLinecap="round"
                vectorEffect="non-scaling-stroke"
                className="stroke-muted-foreground transition-colors duration-300 group-hover:stroke-[var(--brand-cta)]"
              />
            </svg>
            <span
              dir="ltr"
              className="absolute start-0 font-mono text-[9px] text-muted-foreground"
              style={{ top: `calc(${(toY(THRESHOLD) / CHART_H) * 100}% - 13px)` }}
            >
              5 GB
            </span>
          </div>
          <p className="mt-2 font-mono text-[10px] text-muted-foreground" dir="ltr">
            <span className={productBentoIdle.text}><Digits>6.2 GB</Digits></span> &gt; 5 GB
          </p>
        </div>

        <div className="px-2.5 pt-3">
          <div className="rounded-xl border border-border bg-background p-2 opacity-70 shadow-sm transition-[opacity,translate] delay-500 duration-500 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:-translate-y-0.5 group-hover:opacity-100 motion-reduce:opacity-100 motion-reduce:group-hover:translate-y-0">
            <div className="flex items-center gap-1.5">
              <span className="flex size-4 shrink-0 items-center justify-center rounded-[5px] bg-[#19191C]">
                <ArtAppwriteMark className="size-2.5" />
              </span>
              <span className="text-[9px] font-medium uppercase tracking-wide text-muted-foreground">
                Beep
              </span>
              <span className="ms-auto text-[9px] text-muted-foreground">{t('now')}</span>
            </div>
            <p className="mt-1 truncate text-[10.5px] font-semibold leading-tight text-foreground">
              {t('[Critical] Egress spike on storefront-prod')}
            </p>
          </div>
        </div>

        <div className="mt-auto flex flex-wrap gap-1 border-t border-border p-2.5">
          {DELIVERIES.map((delivery, index) => {
            const Icon = delivery.icon
            return (
              <span
                key={delivery.label}
                className="flex items-center gap-1 rounded-md border border-border bg-background px-1.5 py-0.5 text-[10px] text-muted-foreground transition-colors duration-300 group-hover:text-foreground"
                style={{ transitionDelay: `${900 + index * 90}ms` }}
              >
                <Icon className="size-3" aria-hidden />
                {t(delivery.label)}
              </span>
            )
          })}
        </div>
      </div>
    </div>
  )
}
