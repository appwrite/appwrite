import type { CSSProperties } from 'react'
import { ArtChip, ArtPanel, riseStyle } from '@/components/pages/products/_components/ArtParts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/*
 * The demo video's real timeline: Appwrite cut one 480x270 thumbnail every two
 * seconds into a sprite sheet. `falls-timeline.jpg` is its first 12 tiles (4
 * by 3); each tile below is one cue of `timeline.vtt`.
 */
const SPRITE = '/videos/demo/falls-timeline.jpg'
const SPRITE_COLUMNS = 4
const SPRITE_ROWS = 3
const SPRITE_COUNT = SPRITE_COLUMNS * SPRITE_ROWS
const SECONDS_PER_SPRITE = 2
const DURATION_SECONDS = 35
const ACTIVE_SPRITE = 5
const SCRUB_SECONDS = ACTIVE_SPRITE * SECONDS_PER_SPRITE
const SCRUB_PERCENT = (SCRUB_SECONDS / DURATION_SECONDS) * 100

function spriteStyle(index: number): CSSProperties {
  const column = index % SPRITE_COLUMNS
  const row = Math.floor(index / SPRITE_COLUMNS)
  return {
    backgroundImage: `url(${SPRITE})`,
    backgroundSize: `${SPRITE_COLUMNS * 100}% ${SPRITE_ROWS * 100}%`,
    backgroundPosition: `${(column / (SPRITE_COLUMNS - 1)) * 100}% ${(row / (SPRITE_ROWS - 1)) * 100}%`,
  }
}

function clock(seconds: number) {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
}

export function VideosTimelineVisual() {
  const t = useT()

  return (
    <div className="relative mx-auto w-full max-w-[500px] pb-14">
      <ArtPanel className="relative z-[1]" innerClassName="product-tone-shadow p-3" delayMs={60}>
        <div dir="ltr" className="relative aspect-video overflow-hidden rounded-lg bg-black">
          <img
            src="/videos/demo/falls-frame.jpg"
            alt=""
            loading="lazy"
            decoding="async"
            className="absolute inset-0 size-full object-cover"
          />
          <div className="pointer-events-none absolute inset-x-0 bottom-0 h-1/2 bg-[linear-gradient(to_top,rgb(0_0_0/0.6),transparent)]" />
          <div className="absolute inset-x-3 bottom-3">
            {/* Scrub preview, as the Appwrite player draws it over the seek bar. */}
            <div
              className="absolute bottom-5 flex -translate-x-1/2 flex-col items-center gap-1.5"
              style={{ left: `${SCRUB_PERCENT}%` }}
            >
              <div
                className="aspect-video w-[112px] overflow-hidden rounded-lg bg-black shadow-[0_16px_40px_-12px_rgb(0_0_0/0.7)] ring-1 ring-white/20"
                style={spriteStyle(ACTIVE_SPRITE)}
              />
              <span className="rounded-md bg-neutral-950/85 px-1.5 py-0.5 text-[11px] font-semibold tabular-nums text-white ring-1 ring-white/10">
                {clock(SCRUB_SECONDS)}
              </span>
            </div>
            <div className="relative h-[5px] rounded-full bg-white/20">
              <div className="absolute inset-y-0 start-0 rounded-full bg-white/30" style={{ width: '72%' }} />
              <div
                className="product-hero-fill absolute inset-y-0 start-0 origin-left rounded-full bg-white"
                style={
                  {
                    '--fill-delay': '500ms',
                    '--fill-duration': '1.4s',
                    width: `${SCRUB_PERCENT}%`,
                  } as CSSProperties
                }
              />
              <span
                className="absolute top-1/2 size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow-[0_1px_4px_rgb(0_0_0/0.5)]"
                style={{ left: `${SCRUB_PERCENT}%` }}
              />
            </div>
          </div>
        </div>
      </ArtPanel>

      <ArtPanel className="mt-3" innerClassName="p-3.5" delayMs={320}>
        <div className="flex items-center justify-between gap-2">
          <p className="text-[12px] font-semibold text-foreground">{t('Sprite sheet')}</p>
          <code dir="ltr" className="font-mono text-[10px] text-muted-foreground">
            timeline.vtt
          </code>
        </div>
        <div dir="ltr" className="mt-2.5 grid grid-cols-6 gap-1">
          {Array.from({ length: SPRITE_COUNT }, (_, index) => (
            <div
              key={index}
              className={cn(
                'product-hero-rise aspect-video overflow-hidden rounded-sm',
                index === ACTIVE_SPRITE
                  ? 'ring-2 ring-[var(--tone-ink)]'
                  : 'opacity-80 ring-1 ring-border',
              )}
              style={riseStyle(420 + index * 50, spriteStyle(index))}
            />
          ))}
        </div>
      </ArtPanel>

      <ArtChip className="bottom-0 start-[8%]" delayMs={1100} floatDelayMs={900}>
        <p className="text-[11px] font-medium text-foreground">{t('Poster frame included')}</p>
        <p className="text-[10px] text-muted-foreground">{t('Same sprites, same index')}</p>
      </ArtChip>
    </div>
  )
}
