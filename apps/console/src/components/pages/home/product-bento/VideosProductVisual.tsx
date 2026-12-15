import { Captions, Play } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { productBentoContainer, productBentoIdle } from './MockSyntax'

const RENDITIONS = [
  { name: '1080p', hd: true },
  { name: '720p', hd: true },
  { name: '360p', hd: false },
] as const

/** An upload turned into a player: adaptive renditions, subtitles, one embed. */
export function VideosProductVisual() {
  const t = useT()
  return (
    <div className="absolute inset-0 flex flex-col overflow-hidden">
      <div className={cn('flex h-full min-h-0 w-full flex-col', productBentoContainer.shell)}>
        <div className={cn(productBentoContainer.header, 'flex items-center justify-between gap-2 px-3 py-2')}>
          <p dir="ltr" className={cn('truncate font-mono text-[11px]', productBentoIdle.text)}>
            launch-film.mp4
          </p>
          <span className="flex shrink-0 items-center gap-1 text-[10px] text-muted-foreground">
            <span className={cn('size-1.5 rounded-full', 'bg-muted-foreground transition-colors duration-300 group-hover:bg-emerald-500')} />
            {t('Ready')}
          </span>
        </div>

        <div className="p-2.5">
          <div className="relative h-28 overflow-hidden rounded-md border border-border bg-[linear-gradient(140deg,color-mix(in_srgb,var(--foreground)_10%,transparent),color-mix(in_srgb,var(--foreground)_3%,transparent))]">
            <div
              className="absolute inset-0 bg-[radial-gradient(60%_80%_at_70%_20%,color-mix(in_srgb,var(--brand-cta)_22%,transparent),transparent_70%)] opacity-0 transition-opacity duration-500 group-hover:opacity-100 motion-reduce:group-hover:opacity-0"
              aria-hidden
            />
            <span className="absolute left-1/2 top-1/2 flex size-9 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-border bg-background/90 shadow-sm transition-transform duration-300 group-hover:scale-110 motion-reduce:group-hover:scale-100">
              <Play className={cn('ms-0.5 size-3.5 fill-current', productBentoIdle.brandIcon)} aria-hidden />
            </span>
            <span className="absolute bottom-5 left-1/2 -translate-x-1/2 rounded bg-black/55 px-1.5 py-0.5 text-[9px] text-white opacity-0 transition-opacity delay-300 duration-300 group-hover:opacity-100 motion-reduce:opacity-100">
              {t('Ship it before the weekend.')}
            </span>
            <div className="absolute inset-x-2 bottom-2 flex items-center gap-2">
              <div className="h-1 flex-1 overflow-hidden rounded-full bg-foreground/15">
                <div className="h-full w-[28%] rounded-full bg-muted-foreground transition-[width,background-color] duration-[1400ms] ease-out group-hover:w-[64%] group-hover:bg-[var(--brand-cta)] motion-reduce:transition-none" />
              </div>
              <span dir="ltr" className="font-mono text-[9px] tabular-nums text-muted-foreground">
                0:42
              </span>
              <Captions className={cn('size-3', productBentoIdle.brandIcon)} aria-hidden />
            </div>
          </div>

          <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
            {RENDITIONS.map((rendition, index) => (
              <span
                key={rendition.name}
                className="flex items-center gap-1 rounded-md border border-border bg-background px-1.5 py-0.5 text-[10px] text-muted-foreground transition-colors duration-300 group-hover:text-foreground"
                style={{ transitionDelay: `${index * 80}ms` }}
              >
                {rendition.name}
                {rendition.hd ? (
                  <span className="rounded-sm bg-muted px-1 text-[8px] font-semibold">HD</span>
                ) : null}
              </span>
            ))}
            <span dir="ltr" className="ms-auto font-mono text-[9px] text-muted-foreground">
              HLS · DASH · CMAF
            </span>
          </div>
        </div>
      </div>
    </div>
  )
}
