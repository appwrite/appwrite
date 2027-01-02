import {
  Captions,
  Check,
  ChevronLeft,
  Maximize,
  Pause,
  PictureInPicture2,
  Settings,
  Volume2,
} from 'lucide-react'
import { ArtChip, ArtPanel, riseStyle } from '@/components/pages/products/_components/ArtParts'
import { Digits } from '@/components/global/shared/Dollars'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/*
 * A still of the Appwrite embed player, drawn with the classes of the real one
 * (`VideoStreamPlayerControls`): the scrim, the 3px seek bar, the round icon
 * buttons, and the glass settings panel open on Quality. The picture is a frame
 * of the Videos launch film, and the ladder, bitrates and clock are that film's.
 */

const CONTROL_BUTTON_CLASS =
  'relative inline-flex size-8 shrink-0 items-center justify-center rounded-full text-white/90 @md:size-9 [&_svg]:size-4 [&_svg]:drop-shadow-[0_1px_2px_rgb(0_0_0/0.35)] @md:[&_svg]:size-[18px]'

const PANEL_CLASS =
  'w-[15.5rem] max-w-[calc(100%-1rem)] rounded-xl border border-white/10 bg-neutral-950/65 p-1 text-white shadow-[0_24px_60px_-12px_rgb(0_0_0/0.65)] backdrop-blur-2xl backdrop-saturate-150'

const MENU_ROW_CLASS =
  'flex min-h-9 w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] text-white/90'

const SCRIM_CLASS =
  'pointer-events-none absolute inset-x-0 -top-14 bottom-0 bg-[linear-gradient(to_top,rgb(0_0_0/0.74)_0%,rgb(0_0_0/0.5)_30%,rgb(0_0_0/0.2)_62%,transparent_100%)]'

/** Seconds into the 1:16 film where the frame was taken. */
const CURRENT = '0:46'
const DURATION = '1:16'
const PLAYED = 60
const BUFFERED = 78

const LEVELS = [
  { id: '2160', label: '2160p', badge: '4K', bitrate: '19.72 Mbps' },
  { id: '1080', label: '1080p', badge: 'HD', bitrate: '5.25 Mbps' },
  { id: '720', label: '720p', badge: 'HD', bitrate: '2.71 Mbps' },
  { id: '360', label: '360p', badge: null, bitrate: '846 kbps' },
] as const

const EMBED_URL = 'https://appwrite.io/player/6b0ab42d477095ae3bf9?project=…&start=46&muted=1'

function QualityPanel() {
  const t = useT()

  return (
    <div role="presentation" className={PANEL_CLASS}>
      <div className={cn(MENU_ROW_CLASS, 'gap-2 font-semibold text-white')}>
        <ChevronLeft className="size-4 shrink-0 text-white/60 rtl:-scale-x-100" aria-hidden />
        <span className="min-w-0 truncate">{t('Quality')}</span>
      </div>
      <div className="mx-1.5 my-1 h-px bg-white/10" />
      <div className={cn(MENU_ROW_CLASS, 'bg-white/10 text-white')}>
        <span className="flex size-4 shrink-0 items-center justify-center">
          <Check className="size-4 text-white" strokeWidth={2.25} aria-hidden />
        </span>
        <span className="min-w-0 flex-1 truncate">{t('Auto')}</span>
        <bdi className="shrink-0 text-[12px] tabular-nums text-white/45">1080p</bdi>
      </div>
      {LEVELS.map((level) => (
        <div key={level.id} className={MENU_ROW_CLASS}>
          <span className="size-4 shrink-0" />
          <span className="flex min-w-0 flex-1 items-center gap-1.5">
            <bdi className="truncate">{level.label}</bdi>
            {level.badge ? (
              <span className="rounded-[3px] bg-white/15 px-1 text-[9px] font-semibold leading-[14px] tracking-wide text-white/85">
                {level.badge}
              </span>
            ) : null}
          </span>
          <bdi className="shrink-0 text-[12px] tabular-nums text-white/45"><Digits>{level.bitrate}</Digits></bdi>
        </div>
      ))}
    </div>
  )
}

function PlayerStill() {
  return (
    <div className="@container dark relative aspect-video w-full overflow-hidden rounded-xl bg-black shadow-[0_30px_80px_-30px_rgb(0_0_0/0.6)] ring-1 ring-black/10 dark:ring-white/10">
      <img
        src="/videos/demo/lagoon.jpg"
        alt=""
        loading="lazy"
        decoding="async"
        className="absolute inset-0 size-full object-cover"
      />

      <div className="absolute inset-x-0 bottom-0">
        <div aria-hidden className={SCRIM_CLASS} />

        <div className="relative px-2 pb-1 @md:px-3 @md:pb-2">
          <div className="px-1">
            <div className="relative flex h-4 items-center">
              <div className="relative h-[3px] w-full overflow-hidden rounded-full bg-white/20">
                <div className="absolute inset-y-0 start-0 bg-white/30" style={{ width: `${BUFFERED}%` }} />
                <div className="absolute inset-y-0 start-0 bg-white" style={{ width: `${PLAYED}%` }} />
              </div>
            </div>
          </div>

          <div className="flex items-center gap-0.5">
            <span className={CONTROL_BUTTON_CLASS}>
              <Pause className="fill-current" aria-hidden />
            </span>
            <span className={CONTROL_BUTTON_CLASS}>
              <Volume2 aria-hidden />
            </span>
            <span
              dir="ltr"
              className="flex shrink-0 items-baseline gap-1 rounded-md px-1.5 py-1 text-[12px] font-medium tabular-nums tracking-[0.01em] text-white [text-shadow:0_1px_2px_rgb(0_0_0/0.35)] @md:text-[13px]"
            >
              <span>{CURRENT}</span>
              <span className="text-white/40">/</span>
              <span className="text-white/65">{DURATION}</span>
            </span>

            <div className="ms-auto flex shrink-0 items-center gap-0.5">
              <span
                className={cn(
                  CONTROL_BUTTON_CLASS,
                  'after:absolute after:bottom-1 after:left-1/2 after:h-0.5 after:w-3.5 after:-translate-x-1/2 after:rounded-full after:bg-white',
                )}
              >
                <Captions aria-hidden />
              </span>
              <span className={cn(CONTROL_BUTTON_CLASS, 'bg-white/12 text-white')}>
                <Settings className="rotate-[30deg]" aria-hidden />
                <span
                  aria-hidden
                  className="pointer-events-none absolute -end-0.5 top-0.5 rounded-[3px] bg-white px-[3px] text-[8px] font-bold leading-[11px] tracking-wide text-neutral-950 shadow-sm"
                >
                  HD
                </span>
              </span>
              <span className={cn(CONTROL_BUTTON_CLASS, 'hidden @md:inline-flex')}>
                <PictureInPicture2 aria-hidden />
              </span>
              <span className={CONTROL_BUTTON_CLASS}>
                <Maximize aria-hidden />
              </span>
            </div>
          </div>
        </div>
      </div>

      <div className="absolute bottom-[3.75rem] end-2 @md:bottom-[4.25rem] @md:end-3">
        <QualityPanel />
      </div>
    </div>
  )
}

export function VideosPlayerVisual() {
  const t = useT()

  return (
    <div className="relative mx-auto w-full max-w-[560px] pb-14">
      <div className="product-hero-rise" style={riseStyle(80)} aria-hidden>
        <PlayerStill />
      </div>

      <ArtPanel delayMs={320} className="mt-3" innerClassName="px-3 py-2.5">
        <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
          {t('Embed')}
        </p>
        <code dir="ltr" className="mt-1.5 block truncate text-start font-mono text-[11px] text-foreground">
          <span className="text-muted-foreground">{'<iframe src="'}</span>
          {EMBED_URL}
          <span className="text-muted-foreground">{'" …>'}</span>
        </code>
      </ArtPanel>

      <ArtChip className="bottom-0 start-[6%]" delayMs={900} floatDelayMs={600}>
        <p className="text-[11px] font-medium text-foreground">{t('First frame under 100 ms')}</p>
        <p className="text-[10px] text-muted-foreground">{t('Embed on any page')}</p>
      </ArtChip>
    </div>
  )
}
