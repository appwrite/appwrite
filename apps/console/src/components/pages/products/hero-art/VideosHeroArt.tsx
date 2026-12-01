import { FileVideo, MonitorPlay } from 'lucide-react'
import { lazy, Suspense, useEffect, useState } from 'react'
import {
  ArtChip,
  ArtIconBadge,
  ArtLiveDot,
  ArtWindow,
  riseStyle,
} from '@/components/pages/products/_components/ArtParts'
import { Badge } from '@/components/ui/badge'
import { VIDEOS_HERO_DEMO } from '@/lib/videos/demo-videos'
import { useT } from '@/lib/i18n/translate'

const PublicVideoPlayer = lazy(
  () => import('@/components/global/shared/PublicVideoPlayer'),
)

/** The demo's ready HLS renditions, largest first, as its master playlist lists them. */
const LADDER = [
  { name: '1080p', badge: 'HD' },
  { name: '720p', badge: 'HD' },
  { name: '360p', badge: null },
] as const

/**
 * The player only runs in the browser, and starts on its own unless the
 * visitor asked for less motion (then it waits for a click on Play).
 */
function usePlayerStart() {
  const [start, setStart] = useState<{ autoPlay: boolean } | null>(null)
  useEffect(() => {
    setStart({
      autoPlay: !window.matchMedia('(prefers-reduced-motion: reduce)').matches,
    })
  }, [])
  return start
}

export function VideosHeroArt() {
  const t = useT()
  const start = usePlayerStart()

  return (
    <div className="relative isolate px-3 pb-12 pt-12 sm:px-16 sm:pb-8">
      <div className="relative">
        <div
          className="pointer-events-none absolute -inset-10 rounded-[2.5rem] bg-[radial-gradient(60%_60%_at_50%_50%,rgb(var(--tone-rgb)/0.38),rgb(var(--tone2-rgb)/0.16)_55%,transparent_80%)] blur-2xl sm:-inset-16"
          aria-hidden
        />
        <ArtWindow
          className="product-hero-rise relative z-[1] rounded-2xl sm:rounded-3xl"
          style={riseStyle(80)}
          title={<span dir="ltr">{VIDEOS_HERO_DEMO.fileName}</span>}
          trailing={
            <span className="flex items-center gap-1.5">
              <ArtLiveDot className="size-1.5" />
              <span className="rounded bg-[rgb(var(--tone-rgb)/0.16)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--tone-ink)]">
                {t('Streaming')}
              </span>
            </span>
          }
          bodyClassName="p-3 sm:p-4"
        >
          <div className="relative aspect-video overflow-hidden rounded-lg bg-black">
            {start ? (
              <div className="absolute inset-0">
                <Suspense fallback={null}>
                  <PublicVideoPlayer
                    projectId={VIDEOS_HERO_DEMO.projectId}
                    region={VIDEOS_HERO_DEMO.region}
                    videoId={VIDEOS_HERO_DEMO.videoId}
                    title={VIDEOS_HERO_DEMO.title}
                    autoPlay={start.autoPlay}
                    muted
                    loop
                    inline
                  />
                </Suspense>
              </div>
            ) : null}
          </div>
        </ArtWindow>
        <p className="relative z-[1] mt-3 text-center text-[10px] leading-4 text-muted-foreground">
          <a
            href={VIDEOS_HERO_DEMO.sourceHref}
            title={VIDEOS_HERO_DEMO.attribution}
            target="_blank"
            rel="noreferrer"
            className="underline-offset-2 hover:underline"
          >
            {VIDEOS_HERO_DEMO.title}
          </a>
          {' · '}
          {t('Demo video by McPix22')}
          {' · '}
          <a
            href={VIDEOS_HERO_DEMO.licenseHref}
            target="_blank"
            rel="noreferrer"
            className="underline-offset-2 hover:underline"
          >
            {VIDEOS_HERO_DEMO.license}
          </a>
        </p>
      </div>

      <ArtChip className="start-0 top-0 w-[210px]" delayMs={520}>
        <div className="flex items-center gap-2">
          <ArtIconBadge icon={FileVideo} tone="secondary" />
          <div className="min-w-0">
            <p dir="ltr" className="truncate text-[11px] font-medium text-foreground">
              {VIDEOS_HERO_DEMO.fileName}
            </p>
            <p dir="ltr" className="font-mono text-[10px] text-muted-foreground">
              media · {VIDEOS_HERO_DEMO.sizeLabel}
            </p>
          </div>
        </div>
      </ArtChip>

      <ArtChip className="end-0 top-[10%] hidden w-[168px] sm:block" delayMs={820} floatDelayMs={700}>
        <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
          {t('Renditions')}
        </p>
        <ul className="mt-1.5 space-y-1.5">
          {LADDER.map((rung) => (
            <li key={rung.name} className="flex items-center justify-between gap-2">
              <span dir="ltr" className="flex items-center gap-1.5 font-mono text-[11px] text-foreground">
                {rung.name}
                {rung.badge ? (
                  <span className="rounded-[3px] bg-foreground/10 px-1 font-sans text-[9px] font-semibold leading-[14px] tracking-wide text-foreground/80">
                    {rung.badge}
                  </span>
                ) : null}
              </span>
              <Badge variant="success" className="text-[10px]">
                {t('Ready')}
              </Badge>
            </li>
          ))}
        </ul>
      </ArtChip>

      <ArtChip className="bottom-0 start-[6%]" delayMs={1100} floatDelayMs={1200}>
        <div className="flex items-center gap-2">
          <ArtIconBadge icon={MonitorPlay} />
          <div>
            <p className="text-[11px] font-medium text-foreground">{t('Appwrite player')}</p>
            <p className="text-[10px] text-muted-foreground">{t('Embed on any page')}</p>
          </div>
        </div>
      </ArtChip>

      <ArtChip className="bottom-1 end-0 hidden sm:block" delayMs={1300} floatDelayMs={400}>
        <div className="flex items-center gap-2">
          <ArtLiveDot className="size-1.5" />
          <div>
            <p className="text-[11px] font-medium text-foreground">HLS</p>
            <p dir="ltr" className="font-mono text-[10px] text-muted-foreground">
              master.m3u8
            </p>
          </div>
        </div>
      </ArtChip>
    </div>
  )
}
