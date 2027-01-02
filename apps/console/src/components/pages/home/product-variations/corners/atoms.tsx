import {
  ArrowRight,
  Captions,
  Globe,
  Maximize,
  Pause,
  Search,
  Settings,
  Volume2,
} from 'lucide-react'
import type { ComponentType, ReactNode } from 'react'
import type { BoardProductId } from '@/components/pages/home/product-variations/useBoardProducts'
import { Mono, MonoLogo } from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** The one material every piece is made of. */
const SURFACE =
  'border border-black/[0.06] bg-[linear-gradient(180deg,#ffffff,#f3f3f7)] shadow-[0_60px_120px_-48px_rgb(25_25_28/0.45),0_10px_30px_-14px_rgb(25_25_28/0.2)] dark:border-white/10 dark:bg-[linear-gradient(180deg,#2d2d33,#1d1d21)] dark:shadow-[0_60px_120px_-36px_rgb(0_0_0/0.95),inset_0_1.5px_0_rgb(255_255_255/0.1)]'

function Pointer({ className, color }: { className?: string; color?: string }) {
  return (
    <svg viewBox="0 0 24 28" className={cn('absolute', className)} aria-hidden>
      <path
        d="M2 1.5 L2 22.5 L7.6 17.4 L11.3 26 L15.4 24.2 L11.7 15.8 L19.4 15.4Z"
        fill={color ?? '#19191c'}
        stroke="#ffffff"
        strokeWidth="1.6"
        strokeLinejoin="round"
      />
    </svg>
  )
}

function AuthAtom() {
  const t = useT()
  return (
    <div className="relative">
      <div
        className={cn(
          'flex h-[9.5rem] items-center gap-9 rounded-[3rem] ps-14 pe-16 text-[50px] font-medium tracking-[-0.025em] whitespace-nowrap text-foreground',
          SURFACE,
        )}
      >
        <MonoLogo name="google" className="size-[4.75rem]" />
        {t('Continue with Google')}
      </div>
      <Pointer className="-right-3 -bottom-14 w-[4.25rem] drop-shadow-[0_10px_14px_rgb(0_0_0/0.35)]" />
    </div>
  )
}

const CELLS = [
  ['Omar', '$92.50', 'Paid'],
  ['Paige', '$148.00', 'Paid'],
  ['Yuki', '$310.00', 'Sent'],
] as const

function DatabasesAtom() {
  const t = useT()
  return (
    <div className="relative grid grid-cols-3 [mask-image:radial-gradient(ellipse_62%_64%_at_center,black_45%,transparent)]">
      {CELLS.flatMap((row, rowIndex) =>
        row.map((value, columnIndex) => {
          const selected = rowIndex === 1 && columnIndex === 1
          return (
            <div
              key={value + rowIndex}
              className={cn(
                'relative flex h-[8.25rem] w-[17.5rem] items-center justify-center border-e border-b border-foreground/20 text-[46px] tracking-[-0.03em] tabular-nums',
                selected ? cn('z-10 text-[60px] text-foreground', SURFACE) : 'text-foreground/40',
              )}
            >
              {t(value)}
              {selected ? (
                <span className="absolute inset-0 border-[5px] border-[var(--brand-cta)]">
                  <span className="absolute -right-3 -bottom-3 size-5 border-4 border-background bg-[var(--brand-cta)]" />
                </span>
              ) : null}
            </div>
          )
        }),
      )}
    </div>
  )
}

function StorageAtom() {
  return (
    <div className="relative -translate-y-9">
      <img
        src="/images/home/product-prints/photo.webp"
        alt=""
        className="h-[18rem] w-[30rem] max-w-none shadow-[0_60px_120px_-48px_rgb(25_25_28/0.6)]"
      />
      <span className="absolute inset-0 border-[3px] border-[var(--brand-cta)]" />
      {['-left-3 -top-3', '-right-3 -top-3', '-left-3 -bottom-3', '-right-3 -bottom-3'].map(
        (corner) => (
          <span
            key={corner}
            className={cn('absolute size-6 border-[3px] border-[var(--brand-cta)] bg-white', corner)}
          />
        ),
      )}
      <span className="absolute top-full left-1/2 mt-6 -translate-x-1/2 rounded-xl bg-[var(--brand-cta)] px-5 pt-2 pb-2.5 text-[26px] leading-8 font-medium whitespace-nowrap text-white tabular-nums">
        1800 × 1080
      </span>
    </div>
  )
}

const SCHEDULE = [
  { value: '0', field: 'minute' },
  { value: '9', field: 'hour' },
  { value: '*', field: 'day' },
  { value: '*', field: 'month' },
  { value: '1', field: 'weekday' },
] as const

function FunctionsAtom() {
  const t = useT()
  return (
    <div className="flex flex-col items-center">
      <div className="flex gap-5">
        {SCHEDULE.map((part) => (
          <div key={part.field} className="flex flex-col items-center gap-5">
            <span
              className={cn(
                'flex h-44 w-32 items-center justify-center rounded-[2rem] font-mono text-[84px] leading-none',
                SURFACE,
                part.value === '*' ? 'text-foreground/35' : 'text-foreground',
              )}
            >
              <span className={part.value === '*' ? 'translate-y-4' : undefined}>{part.value}</span>
            </span>
            <span className="text-[24px] text-muted-foreground">{t(part.field)}</span>
          </div>
        ))}
      </div>
      <p className="mt-9 flex items-center gap-4 text-[34px] tracking-[-0.02em] text-foreground">
        <span className="size-3.5 rounded-full bg-[var(--brand-cta)]" />
        {t('Runs every Monday at 09:00')}
      </p>
    </div>
  )
}

function MessagingAtom() {
  const t = useT()
  return (
    <div className={cn('flex w-[48rem] items-center gap-8 rounded-[3.25rem] p-9 pe-11', SURFACE)}>
      <span className="flex size-[7.25rem] shrink-0 items-center justify-center rounded-[1.9rem] bg-[var(--brand-cta)] text-[62px] font-semibold text-white">
        A
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline justify-between">
          <span className="text-[38px] font-semibold tracking-[-0.025em] text-foreground">
            {t('Your order has shipped')}
          </span>
          <span className="text-[26px] text-muted-foreground">{t('now')}</span>
        </div>
        <p className="mt-1 text-[34px] tracking-[-0.02em] text-foreground/75">
          {t('It should reach you on Thursday.')}
        </p>
      </div>
    </div>
  )
}

function VideosAtom() {
  return (
    <div className={cn('w-[50rem] rounded-[3rem] px-11 pt-12 pb-9', SURFACE)}>
      <div className="relative h-4 rounded-full bg-foreground/12">
        <span className="absolute inset-y-0 start-0 w-[78%] rounded-full bg-foreground/15" />
        <span className="absolute inset-y-0 start-0 w-[46%] rounded-full bg-[var(--brand-cta)]" />
        <span className="absolute top-1/2 left-[46%] size-10 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow-[0_4px_14px_rgb(0_0_0/0.4)]" />
      </div>
      <div className="mt-10 flex items-center gap-9 text-foreground">
        <Pause className="size-14 fill-current" strokeWidth={0} aria-hidden />
        <Volume2 className="size-12" strokeWidth={1.75} aria-hidden />
        <span className="text-[34px] tracking-[-0.02em] tabular-nums">
          1:24 <span className="text-muted-foreground">/ 3:02</span>
        </span>
        <span className="ms-auto flex items-center gap-9">
          <Captions className="size-12" strokeWidth={1.75} aria-hidden />
          <Settings className="size-12" strokeWidth={1.75} aria-hidden />
          <Maximize className="size-11" strokeWidth={1.75} aria-hidden />
        </span>
      </div>
    </div>
  )
}

function Flag({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <span
      className={cn(
        'absolute rounded-2xl rounded-ss-sm px-5 pt-1.5 pb-2 text-[28px] leading-9 font-medium whitespace-nowrap',
        className,
      )}
    >
      {children}
    </span>
  )
}

function RealtimeAtom() {
  const t = useT()
  return (
    <p className="font-aeonik-pro relative -translate-y-7 text-[104px] max-sm:[zoom:0.88] leading-none tracking-[-0.045em] whitespace-nowrap text-foreground">
      {t('Launch on')}{' '}
      <span className="relative inline-block bg-[#7c67fe]/30 px-2 py-3 shadow-[inset_-5px_0_0_#7c67fe]">
        {t('Friday')}
        <Flag className="bottom-full left-[calc(100%-5px)] bg-[#7c67fe] tracking-normal text-white">
          Ana
        </Flag>
      </span>
      <Pointer className="top-[122%] left-[24%] w-14" color="#85dbd8" />
      <Flag className="top-[152%] left-[32%] bg-[#85dbd8] tracking-normal text-[#19191c]">Ben</Flag>
    </p>
  )
}

function SitesAtom() {
  const t = useT()
  return (
    <div className={cn('flex w-[50rem] items-center gap-9 rounded-[3rem] p-10 pe-12', SURFACE)}>
      <span className="flex size-[7.5rem] shrink-0 items-center justify-center rounded-[2rem] bg-foreground text-background">
        <Globe className="size-16" strokeWidth={1.5} aria-hidden />
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-[46px] leading-tight font-medium tracking-[-0.03em] text-foreground">
          www.acme.store
        </p>
        <p className="mt-1 text-[28px] text-muted-foreground">{t('main, 38 seconds ago')}</p>
      </div>
      <span className="flex items-center gap-4 text-[34px] tracking-[-0.02em] text-foreground">
        <span className="size-5 rounded-full bg-[#3ecf9a] shadow-[0_0_0_10px_rgb(62_207_154/0.18)]" />
        {t('Live')}
      </span>
    </div>
  )
}

function DomainsAtom() {
  const t = useT()
  return (
    <div
      className={cn('flex h-[9.5rem] w-[50rem] items-center gap-8 rounded-full ps-12 pe-5', SURFACE)}
    >
      <Search className="size-14 shrink-0 text-muted-foreground" strokeWidth={1.75} aria-hidden />
      <span className="flex flex-1 items-center text-[56px] tracking-[-0.035em] text-foreground">
        acme.store
        <span className="ms-1.5 h-16 w-1 bg-[var(--brand-cta)]" />
      </span>
      <span className="flex h-28 items-center rounded-full bg-foreground px-12 text-[38px] font-medium tracking-[-0.02em] text-background">
        {t('Buy')}
      </span>
    </div>
  )
}

function AnalyticsAtom() {
  const t = useT()
  const line = 'M0 330 C90 318 130 262 210 268 S330 300 400 214 S520 96 610 112 S730 70 800 26'
  return (
    <div className="relative h-[24rem] w-[50rem]">
      <svg viewBox="0 0 800 384" className="absolute inset-0 h-full w-full overflow-visible [mask-image:linear-gradient(to_right,transparent,black_18%,black_82%,transparent)]" aria-hidden>
        <defs>
          <linearGradient id="corners-analytics" x1="0" x2="0" y1="0" y2="1">
            <stop offset="0" stopColor="#fd366e" stopOpacity="0.34" />
            <stop offset="1" stopColor="#fd366e" stopOpacity="0" />
          </linearGradient>
        </defs>
        <path d={`${line} V384 H0Z`} fill="url(#corners-analytics)" />
        <path d={line} fill="none" stroke="#fd366e" strokeWidth="9" strokeLinecap="round" />
        <path d="M400 214 V384" stroke="currentColor" strokeWidth="2.5" strokeDasharray="3 11" strokeLinecap="round" className="text-foreground/50" />
        <circle cx="400" cy="214" r="19" fill="#fd366e" stroke="#ffffff" strokeWidth="8" />
      </svg>
      <div className={cn('absolute top-0 left-[5.5rem] rounded-[1.9rem] px-9 pt-6 pb-7', SURFACE)}>
        <p className="text-[25px] text-muted-foreground">{t('Tuesday')}</p>
        <p className="text-[46px] leading-tight font-medium tracking-[-0.03em] text-foreground tabular-nums">
          {t('4,218 visitors')}
        </p>
      </div>
    </div>
  )
}

function MonitorsAtom() {
  const t = useT()
  return (
    <div className={cn('flex w-[52rem] items-center gap-9 rounded-[3rem] p-10', SURFACE)}>
      <span className="flex size-28 shrink-0 items-center justify-center rounded-full bg-[var(--brand-cta)]/18">
        <span className="size-11 rounded-full bg-[var(--brand-cta)]" />
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-[46px] leading-tight font-medium tracking-[-0.03em] text-foreground">
          {t('API health')}
        </p>
        <p className="mt-1 text-[28px] whitespace-nowrap text-muted-foreground tabular-nums">
          {t('2,410 ms, limit 2,000 ms')}
        </p>
      </div>
      <span className="flex h-24 items-center rounded-[1.75rem] bg-foreground px-9 text-[32px] font-medium tracking-[-0.02em] text-background">
        {t('Acknowledge')}
      </span>
    </div>
  )
}

function FirewallAtom() {
  const t = useT()
  return (
    <div className="flex items-center gap-7 text-[42px] tracking-[-0.025em] whitespace-nowrap max-sm:[zoom:0.86]">
      <span className={cn('flex h-32 items-center gap-6 rounded-[2.5rem] ps-11 pe-7', SURFACE)}>
        <span className="text-foreground">{t('Path')}</span>
        <span className="text-muted-foreground">{t('starts with')}</span>
        <Mono className="flex h-[4.75rem] items-center rounded-[1.25rem] bg-foreground/[0.07] px-6 text-[38px] text-foreground">
          /wp-admin
        </Mono>
      </span>
      <ArrowRight
        className="icon-no-rtl-flip size-12 text-muted-foreground"
        strokeWidth={1.75}
        aria-hidden
      />
      <span className="flex h-32 items-center rounded-[2.5rem] bg-[var(--brand-cta)] px-12 font-medium text-white shadow-[0_40px_80px_-30px_rgb(253_54_110/0.7)]">
        {t('Deny')}
      </span>
    </div>
  )
}

function ReviewsAtom() {
  const t = useT()
  return (
    <div className="flex items-center gap-12">
      <span
        className={cn(
          'relative flex size-72 items-center justify-center rounded-full',
          SURFACE,
        )}
      >
        <svg viewBox="0 0 200 200" className="absolute inset-3 -rotate-90" aria-hidden>
          <circle cx="100" cy="100" r="92" fill="none" stroke="currentColor" strokeWidth="7" className="text-foreground/10" />
          <circle cx="100" cy="100" r="92" fill="none" stroke="#fd366e" strokeWidth="7" strokeLinecap="round" strokeDasharray="555 578" />
        </svg>
        <span className="font-aeonik-pro text-[150px] leading-none text-foreground">S</span>
      </span>
      <div>
        <p className="text-[28px] text-muted-foreground">{t('Merge confidence')}</p>
        <p className="mt-1 text-[60px] leading-tight font-medium tracking-[-0.035em] whitespace-nowrap text-foreground">
          {t('Ready to merge')}
        </p>
      </div>
    </div>
  )
}

export const ATOMS: Record<BoardProductId, ComponentType> = {
  auth: AuthAtom,
  databases: DatabasesAtom,
  storage: StorageAtom,
  functions: FunctionsAtom,
  messaging: MessagingAtom,
  videos: VideosAtom,
  realtime: RealtimeAtom,
  sites: SitesAtom,
  domains: DomainsAtom,
  analytics: AnalyticsAtom,
  monitors: MonitorsAtom,
  firewall: FirewallAtom,
  reviews: ReviewsAtom,
}
