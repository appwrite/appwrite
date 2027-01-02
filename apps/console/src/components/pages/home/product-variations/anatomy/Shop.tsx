import { Lock, Pause } from 'lucide-react'
import { Mono } from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const PRINTS = [
  { name: 'Noon', price: '$42', image: 'noon' },
  { name: 'Dusk', price: '$42', image: 'dusk' },
  { name: 'Midnight', price: '$48', image: 'midnight' },
] as const

const PANEL =
  'absolute rounded-xl border border-foreground/10 bg-card p-4 shadow-[0_18px_40px_-22px_rgb(0_0_0/0.45)] dark:border-white/10'

const VISITORS = [18, 22, 20, 27, 31, 28, 36, 34, 43, 47, 44, 56]

/** The customer's phone, on top of the browser. `dimmed` is the veil the light puts over everything it doesn't show. */
export function ShopPhone({ dimmed = false }: { dimmed?: boolean }) {
  const t = useT()
  return (
    <div className="absolute top-[350px] left-[124px]" aria-hidden>
      <div
        className={cn(
          'relative h-[290px] w-[186px] overflow-hidden rounded-[30px] border-[6px] border-[#101013] bg-[#101013] ring-1 ring-white/15',
          !dimmed && 'shadow-[0_30px_60px_-24px_rgb(0_0_0/0.7)]',
        )}
      >
        <img
          src="/images/home/product-phone/wallpaper.webp"
          alt=""
          className="absolute inset-0 h-full w-full rounded-[24px] object-cover"
        />
        <p className="font-aeonik-pro relative pt-7 text-center text-[44px] leading-none font-light tracking-[-0.03em] text-white">
          9:41
        </p>
        <div className="absolute inset-x-2 bottom-[60px] flex items-center gap-2 rounded-2xl bg-white/85 p-2 text-[#19191c]">
          <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-[#7c67fe] text-[14px] font-semibold text-white">
            A
          </span>
          <span className="min-w-0 text-[10.5px] leading-[14px]">
            <span className="block font-semibold">Acme Prints</span>
            {t('Your order has shipped')}
          </span>
        </div>
        <span className="absolute bottom-2 left-1/2 h-1 w-16 -translate-x-1/2 rounded-full bg-white/70" />
      </div>
      {dimmed ? <span className="absolute inset-0 rounded-[30px] bg-background/58" /> : null}
    </div>
  )
}

/**
 * A print shop and everything around it, drawn on the 1232 × 640 canvas the
 * regions in `Anatomy` are measured on.
 */
export function Shop() {
  const t = useT()
  return (
    <div className="absolute inset-0 text-foreground" aria-hidden>
      {/* The browser: the shop itself. */}
      <div className="absolute top-0 left-[180px] h-[592px] w-[650px] overflow-hidden rounded-2xl border border-foreground/10 bg-white shadow-[0_40px_90px_-46px_rgb(0_0_0/0.55)] dark:border-white/10 dark:bg-[#1f1f23]">
        <div className="relative flex h-12 items-center border-b border-foreground/10 bg-[#f4f4f7] px-4 dark:bg-[#27272c]">
          <span className="flex gap-1.5">
            <span className="size-2.5 rounded-full bg-foreground/15" />
            <span className="size-2.5 rounded-full bg-foreground/15" />
            <span className="size-2.5 rounded-full bg-foreground/15" />
          </span>
          <span className="absolute left-[170px] flex h-8 w-[310px] items-center justify-center gap-2 rounded-lg bg-white text-[13px] dark:bg-[#1a1a1d]">
            <Lock className="size-3 text-muted-foreground" />
            www.acme.store
          </span>
        </div>

        <div className="flex h-14 items-center gap-7 px-7 text-[13px]">
          <span className="font-aeonik-pro text-[19px] font-medium tracking-[-0.03em]">
            Acme Prints
          </span>
          <span className="text-muted-foreground">{t('Shop')}</span>
          <span className="text-muted-foreground">{t('Artists')}</span>
          <span className="text-muted-foreground">{t('Framing')}</span>
          <span className="ms-auto flex items-center gap-2.5">
            Paige
            <span className="flex size-8 items-center justify-center rounded-full bg-[#7c67fe] text-[11px] font-medium text-white">
              PT
            </span>
          </span>
        </div>

        {/* Hero: the film, and the set it sells. */}
        <div className="flex gap-6 px-7 pt-1">
          <div className="relative h-[232px] w-[336px] shrink-0 overflow-hidden rounded-xl">
            <img
              src="/images/home/product-prints/dawn.webp"
              alt=""
              className="absolute inset-0 h-full w-full object-cover"
            />
            <span className="absolute inset-x-0 bottom-0 h-20 bg-gradient-to-t from-black/50 to-transparent" />
            <span className="absolute inset-x-4 bottom-3.5 flex items-center gap-3 text-white">
              <Pause className="size-3.5 fill-current" strokeWidth={0} />
              <span className="relative h-1 flex-1 rounded-full bg-white/35">
                <span className="absolute inset-y-0 left-0 w-[38%] rounded-full bg-white" />
              </span>
              <Mono className="text-[11px]">0:24</Mono>
            </span>
          </div>
          <div className="flex min-w-0 flex-1 flex-col pt-2">
            <p className="font-aeonik-pro text-[30px] leading-[1.04] tracking-[-0.035em]">
              {t('One mountain, four skies')}
            </p>
            <p className="mt-3 text-[13px] leading-5 text-muted-foreground">
              {t('A set of four prints on heavy cotton paper.')}
            </p>
            <span className="mt-5 flex h-10 w-[176px] items-center justify-center rounded-lg bg-foreground text-[13px] font-medium text-background">
              {t('Buy the set, $148')}
            </span>
            <span className="mt-4 flex items-center gap-2 text-[13px]">
              <span className="size-2 rounded-full bg-[#3ecf9a]" />
              {t('12 people are looking at it')}
            </span>
          </div>
        </div>

        {/* The prints. The first column sits under the phone. */}
        <div className="flex gap-4 px-7 pt-6 ps-[158px]">
          {PRINTS.map((print) => (
            <div key={print.name} className="flex-1">
              <img
                src={`/images/home/product-prints/${print.image}.webp`}
                alt=""
                className="h-[150px] w-full rounded-lg object-cover"
              />
              <p className="mt-2.5 flex justify-between text-[13px]">
                <span>{t(print.name)}</span>
                <span className="text-muted-foreground">{print.price}</span>
              </p>
            </div>
          ))}
        </div>
      </div>

      <ShopPhone />

      {/* What the team sees. */}
      <div className={cn(PANEL, 'top-[96px] left-[850px] h-[124px] w-[212px]')}>
        <p className="flex items-baseline justify-between text-[12px] text-muted-foreground">
          {t('Visitors today')}
          <span className="text-[17px] font-medium text-foreground tabular-nums">4,218</span>
        </p>
        <div className="mt-3 flex h-[56px] items-end gap-1.5">
          {VISITORS.map((value, index) => (
            <span
              key={index}
              className={cn(
                'flex-1 rounded-[3px]',
                index === VISITORS.length - 1 ? 'bg-[#7c67fe]' : 'bg-foreground/15',
              )}
              style={{ height: `${value}px` }}
            />
          ))}
        </div>
      </div>
      <div className={cn(PANEL, 'top-[232px] left-[850px] h-[106px] w-[212px]')}>
        <p className="flex items-baseline justify-between text-[12px] text-muted-foreground">
          {t('Shop health')}
          <span className="text-[13px] text-foreground">{t('All good')}</span>
        </p>
        <div className="mt-3.5 flex h-9 justify-between">
          {Array.from({ length: 26 }, (_, index) => (
            <span
              key={index}
              className={cn('w-[4px] rounded-full', index === 17 ? 'bg-[#fe9567]' : 'bg-[#3ecf9a]/80')}
            />
          ))}
        </div>
      </div>
      <div className={cn(PANEL, 'top-[350px] left-[850px] h-[112px] w-[212px]')}>
        <p className="flex items-baseline justify-between text-[12px] text-muted-foreground">
          {t('Scraper')}
          <span className="text-[13px] text-foreground">{t('Denied')}</span>
        </p>
        <div className="mt-3 space-y-1.5 font-mono text-[11px] leading-4">
          <p className="flex justify-between">
            GET /prints <span className="text-[#fd366e]">403</span>
          </p>
          <p className="flex justify-between">
            GET /prints?page=2 <span className="text-[#fd366e]">403</span>
          </p>
        </div>
      </div>
      <div className={cn(PANEL, 'top-[474px] left-[850px] flex h-[118px] w-[212px] items-center gap-4')}>
        <span className="flex size-14 shrink-0 items-center justify-center rounded-full border-[3px] border-[#3ecf9a] text-[24px] font-medium">
          S
        </span>
        <span className="text-[12px] leading-[17px] text-muted-foreground">
          <span className="block text-[14px] leading-5 text-foreground">{t('Ready to merge')}</span>
          {t('Add gift wrapping')}
        </span>
      </div>
    </div>
  )
}
