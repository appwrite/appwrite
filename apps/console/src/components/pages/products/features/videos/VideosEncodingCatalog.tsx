import { ArrowUpRight, Cpu, Gpu, type LucideIcon } from 'lucide-react'
import type { CSSProperties, ReactNode } from 'react'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import {
  ArtIconBadge,
  ArtPanel,
} from '@/components/pages/products/_components/ArtParts'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

type EncoderTile = {
  id: 'cpu' | 'gpu'
  title: string
  plan: string
  description: string
  icon: LucideIcon
  points: string[]
  /** How long the 4K rendition bar takes to fill: a picture of the difference, not a measurement. */
  fillSeconds: number
}

const ENCODERS: EncoderTile[] = [
  {
    id: 'cpu',
    title: 'CPU encoding',
    plan: 'Every plan',
    description:
      'Renditions encode in the background on every plan and report status and progress until each one is ready to stream.',
    icon: Cpu,
    points: [
      'Any profile, any output',
      'Status and progress on every rendition',
    ],
    fillSeconds: 6,
  },
  {
    id: 'gpu',
    title: 'GPU encoding',
    plan: 'Enterprise',
    description:
      'Encode on dedicated GPUs to get long and 4K videos ready in a fraction of the time, with no queue behind other uploads.',
    icon: Gpu,
    points: [
      'Dedicated GPUs for your organization',
      'Built for long and 4K sources',
    ],
    fillSeconds: 1.6,
  },
]

function EncodeBar({ tile }: { tile: EncoderTile }) {
  const t = useT()

  return (
    <div className="rounded-lg border border-border bg-muted/30 px-3 py-2.5">
      <div className="flex items-center justify-between gap-2 text-[11px]">
        <span dir="ltr" className="font-mono text-foreground">
          2160p
          <span className="ms-1.5 rounded-[3px] bg-foreground/10 px-1 font-sans text-[9px] font-semibold leading-[14px] tracking-wide text-foreground/80">
            4K
          </span>
        </span>
        <span className="text-muted-foreground">{t('Encoding')}</span>
      </div>
      <div className="mt-2 h-1 overflow-hidden rounded-full bg-muted">
        <div
          className={cn(
            'product-hero-fill h-full origin-left rounded-full',
            tile.id === 'gpu'
              ? 'bg-[var(--tone-ink)] shadow-[0_0_10px_rgb(var(--tone-rgb)/0.6)]'
              : 'bg-foreground/45',
          )}
          style={
            {
              '--fill-delay': '500ms',
              '--fill-duration': `${tile.fillSeconds}s`,
              animationTimingFunction: 'linear',
            } as CSSProperties
          }
        />
      </div>
    </div>
  )
}

function Tile({
  tile,
  index,
  action,
}: {
  tile: EncoderTile
  index: number
  action?: ReactNode
}) {
  const t = useT()
  const enterprise = tile.id === 'gpu'

  return (
    // Enterprise features wear the palette's purple.
    <div
      className="h-full"
      data-product-tone={enterprise ? 'purple' : undefined}
    >
      <ArtPanel
        className="h-full"
        innerClassName={cn(
          'flex h-full flex-col p-5',
          enterprise &&
            'border-[rgb(var(--tone-rgb)/0.45)] dark:border-[rgb(var(--tone-rgb)/0.45)]',
        )}
        delayMs={120 + index * 140}
      >
        <div className="flex items-start justify-between gap-3">
          <ArtIconBadge
            icon={tile.icon}
            tone={enterprise ? 'primary' : 'secondary'}
            className="size-9"
          />
          {enterprise ? (
            <span className="shrink-0 rounded-full bg-[rgb(var(--tone-rgb)/0.14)] px-2 py-0.5 text-[11px] font-medium text-[var(--tone-ink)]">
              {t(tile.plan)}
            </span>
          ) : (
            <Badge variant="info" className="shrink-0 text-[11px]">
              {t(tile.plan)}
            </Badge>
          )}
        </div>
        <h4 className="mt-4 text-[15px] font-semibold text-foreground">
          {t(tile.title)}
        </h4>
        <p className="mt-1.5 text-[13px] leading-6 text-muted-foreground">
          {t(tile.description)}
        </p>
        <ul className="mt-4 space-y-1.5">
          {tile.points.map((point) => (
            <li
              key={point}
              className="flex items-center gap-2 text-[12.5px] text-foreground/85"
            >
              <span
                className={cn(
                  'size-1 rounded-full',
                  enterprise ? 'bg-[var(--tone-ink)]' : 'bg-foreground/40',
                )}
                aria-hidden
              />
              {t(point)}
            </li>
          ))}
        </ul>
        <div className="mt-5">
          <EncodeBar tile={tile} />
        </div>
        {action ? (
          <div className="mt-5 pt-1">{action}</div>
        ) : (
          <div className="mt-auto" />
        )}
      </ArtPanel>
    </div>
  )
}

export function VideosEncodingCatalog() {
  const t = useT()

  return (
    <div className="mx-auto grid max-w-4xl gap-3 text-start sm:grid-cols-2">
      {ENCODERS.map((tile, index) => (
        <Tile
          key={tile.id}
          tile={tile}
          index={index}
          action={
            tile.id === 'gpu' ? (
              <Button
                variant="outline"
                size="sm"
                className="h-9 bg-background/60 text-[13px]"
                asChild
              >
                <ContactSalesLink source="videos">
                  {t('Contact sales')}
                  <ArrowUpRight
                    className="size-3.5 rtl:-scale-x-100"
                    aria-hidden
                  />
                </ContactSalesLink>
              </Button>
            ) : undefined
          }
        />
      ))}
    </div>
  )
}
