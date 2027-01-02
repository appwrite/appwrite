import {
  Check,
  ChevronLeft,
  Lock,
  Mail,
  Menu,
  MessageCircle,
  Pause,
  Plus,
  RotateCcw,
  RotateCw,
  Search,
  ShoppingBag,
} from 'lucide-react'
import type { ComponentType, ReactNode } from 'react'
import type { BoardProductId } from '@/components/pages/home/product-variations/useBoardProducts'
import { MonoLogo } from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { Picture, Screen } from './Device'

/** What each product looks like from the other side: on the phone of whoever it is for. */

const DISPLAY = 'font-aeonik-pro font-medium tracking-[-0.03em]'

function ShopMark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" className={className} fill="currentColor">
      <path d="M2 19 9 6l4.2 7.6L15.6 10 22 19z" />
    </svg>
  )
}

function SignIn() {
  const t = useT()
  return (
    <Screen className="bg-white text-[#19191c]" time="6:12">
      <Picture name="welcome" className="absolute inset-x-0 top-0 h-[318px] w-full" />
      <div className="absolute inset-x-0 top-36 h-[175px] bg-gradient-to-b from-transparent to-white" />
      <div className="relative mt-auto px-5 pb-9">
        <ShopMark className="size-7" />
        <p className={cn(DISPLAY, 'mt-2 text-[28px] leading-[1.08]')}>
          {t('Welcome back to')}
          <br />
          Acme Prints
        </p>
        <div className="mt-5 grid gap-2 text-[14px] font-medium">
          <span className="flex h-11 items-center justify-center gap-2 rounded-full bg-[#19191c] text-white">
            <MonoLogo name="apple" className="size-[17px] -translate-y-px" />
            {t('Continue with Apple')}
          </span>
          <span className="flex h-11 items-center justify-center gap-2 rounded-full border border-[#d8d8db]">
            <MonoLogo name="google" />
            {t('Continue with Google')}
          </span>
          <span className="flex h-9 items-center justify-center text-[#56565c]">{t('Email me a code')}</span>
        </div>
      </div>
    </Screen>
  )
}

const ORDERS = [
  ['sites', 'Four skies, set of 4', '#8214', '$148.00', 'Packing'],
  ['domains', 'Dusk, 50 × 70', '#8187', '$42.00', 'Shipped'],
  ['monitors', 'Stars, 30 × 40', '#8102', '$38.00', 'Delivered'],
  ['auth', 'Dawn, 50 × 70', '#7966', '$42.00', 'Delivered'],
  ['storage', 'Morning, 30 × 40', '#7731', '$38.00', 'Delivered'],
  ['reviews', 'First light, 50 × 70', '#7540', '$42.00', 'Delivered'],
] as const

function Orders() {
  const t = useT()
  return (
    <Screen className="bg-[#f4f4f7] text-[#19191c]" time="7:45">
      <div className="px-4 pt-14">
        <p className={cn(DISPLAY, 'text-[30px] leading-9')}>{t('Your orders')}</p>
        <span className="mt-2.5 flex h-9 items-center gap-2 rounded-xl bg-[#e4e4e7] px-3 text-[13px] text-[#6c6c71]">
          <Search className="size-3.5" />
          {t('Search 14 orders')}
        </span>
      </div>
      <div className="mt-3 flex-1 rounded-t-[22px] bg-white px-4">
        {ORDERS.map(([picture, name, id, price, status], index) => (
          <div
            key={id}
            className="flex h-[68px] items-center gap-3 border-[#ededf0] not-last:border-b"
          >
            <Picture name={picture} className="size-11 rounded-lg" />
            <span className="min-w-0 flex-1">
              <span className="block text-[13px] leading-[18px] font-medium">{t(name)}</span>
              <span className="block text-[12px] leading-4 text-[#818186]">{id}</span>
            </span>
            <span className="text-end">
              <span className="block text-[13px] leading-[18px] font-medium tabular-nums">{price}</span>
              <span className={cn('block text-[12px] leading-4', index ? 'text-[#818186]' : 'text-[#ca2b58]')}>
                {t(status)}
              </span>
            </span>
          </div>
        ))}
      </div>
    </Screen>
  )
}

const LIBRARY = [
  'auth', 'databases', 'storage', 'functions', 'messaging', 'videos',
  'realtime', 'sites', 'domains', 'analytics', 'monitors', 'firewall',
] as const

function Library() {
  const t = useT()
  return (
    <Screen className="bg-[#0e0e10] text-white" time="9:20">
      <div className="flex items-end justify-between px-4 pt-14 pb-3">
        <p className={cn(DISPLAY, 'text-[30px] leading-9')}>{t('Prints')}</p>
        <span className="mb-1 flex size-7 items-center justify-center rounded-full bg-white/12">
          <Plus className="size-4" />
        </span>
      </div>
      <div className="grid grid-cols-3 gap-0.5">
        {LIBRARY.map((name) => (
          <Picture key={name} name={name} className="aspect-square w-full" />
        ))}
      </div>
      <div className="absolute inset-x-2.5 bottom-6 flex items-center gap-3 rounded-[20px] bg-[#2d2d31] p-3">
        <Picture name="reviews" className="size-11 rounded-[10px]" />
        <span className="min-w-0 flex-1">
          <span className="flex justify-between text-[13px] leading-[18px] font-medium">
            first-light.tif
            <span className="font-normal text-white/60 tabular-nums">64%</span>
          </span>
          <span className="mt-2 block h-1 overflow-hidden rounded-full bg-white/15">
            <span className="block h-full w-[64%] rounded-full bg-white" />
          </span>
        </span>
      </div>
    </Screen>
  )
}

const RUN = [
  ['Card charged', '11:05:02'],
  ['Receipt sent', '11:05:03'],
  ['Prints queued', '11:05:03'],
] as const

function Receipt() {
  const t = useT()
  return (
    <Screen className="bg-white text-[#19191c]" time="11:05">
      <div className="flex flex-col items-center px-5 pt-24">
        <span className="flex size-12 items-center justify-center rounded-full bg-[#19191c] text-white">
          <Check className="size-6" strokeWidth={2.25} />
        </span>
        <p className="mt-5 text-[14px] text-[#6c6c71]">{t('Thank you, Paige')}</p>
        <p className={cn(DISPLAY, 'text-[46px] leading-[54px]')}>$148.00</p>
        <p className="text-[13px] text-[#6c6c71]">{t('Visa ending 4242')}</p>
      </div>
      <div className="mx-5 mt-9 border-t border-[#e4e4e7]">
        {RUN.map(([step, at]) => (
          <span
            key={step}
            className="flex h-12 items-center justify-between border-b border-[#e4e4e7] text-[14px]"
          >
            {t(step)}
            <span className="text-[13px] text-[#818186] tabular-nums">{at}</span>
          </span>
        ))}
      </div>
      <span className="mx-5 mt-auto mb-9 flex h-11 items-center justify-center rounded-full bg-[#ededf0] text-[14px] font-medium">
        {t('Follow this order')}
      </span>
    </Screen>
  )
}

function Notice({
  icon,
  tint,
  from,
  when,
  children,
}: {
  icon: ReactNode
  tint: string
  from: string
  when: string
  children: ReactNode
}) {
  const t = useT()
  return (
    <div className="flex items-center gap-2.5 rounded-[20px] bg-[#2b2430]/55 p-3 backdrop-blur-xl">
      <span className={cn('flex size-9 shrink-0 items-center justify-center rounded-[10px]', tint)}>{icon}</span>
      <span className="min-w-0 flex-1">
        <span className="flex justify-between text-[13px] leading-[17px] font-semibold">
          {from}
          <span className="font-normal text-white/65">{t(when)}</span>
        </span>
        <span className="block text-[13px] leading-[17px] text-white/90">{children}</span>
      </span>
    </div>
  )
}

function LockScreen() {
  const t = useT()
  return (
    <Screen className="text-white" time="&nbsp;">
      <Picture name="wallpaper" className="absolute inset-0 h-full w-full" />
      <div className="absolute inset-x-0 top-0 h-64 bg-gradient-to-b from-[#3a2233]/55 to-transparent" />
      <div className="relative pt-[70px] text-center">
        <p className="text-[15px] font-medium text-white/90">{t('Thursday, May 14')}</p>
        <p className="font-aeonik-pro text-[82px] leading-[78px] font-medium tracking-[-0.05em]">12:30</p>
      </div>
      <div className="relative mt-auto grid gap-1.5 px-2.5 pb-8">
        <Notice icon={<ShopMark className="size-5" />} tint="bg-[#19191c]" from="Acme Prints" when="now">
          {t('Your order has shipped. It arrives on Friday.')}
        </Notice>
        <Notice
          icon={<MessageCircle className="size-5 fill-white" />}
          tint="bg-[#30c552]"
          from="Acme"
          when="now"
        >
          {t('Track it at acme.store/8214')}
        </Notice>
        <Notice icon={<Mail className="size-5" />} tint="bg-[#1f8cf5]" from="Acme Prints" when="1m">
          {t('Your invoice for $148.00')}
        </Notice>
      </div>
    </Screen>
  )
}

const CHAPTERS = [
  ['auth', 'Before dawn', '0:00'],
  ['functions', 'The clear hours', '0:41'],
  ['sites', 'The last sun', '1:22'],
  ['firewall', 'And the stars', '1:58'],
] as const

function Film() {
  const t = useT()
  return (
    <Screen className="bg-black text-white" time="14:40">
      <div className="relative mt-12 h-[153px]">
        <Picture name="film" className="h-full w-full" />
        <div className="absolute inset-0 bg-black/20" />
        <div className="absolute inset-0 flex items-center justify-center gap-8">
          <RotateCcw className="size-5" />
          <Pause className="size-8 fill-white" strokeWidth={0} />
          <RotateCw className="size-5" />
        </div>
        <div className="absolute inset-x-3 bottom-2.5">
          <div className="flex justify-between text-[11px] font-medium tabular-nums">
            <span>0:58</span>
            <span>2:14</span>
          </div>
          <div className="mt-1 flex gap-0.5">
            {[100, 41, 0, 0].map((played, index) => (
              <span key={index} className="h-[3px] flex-1 overflow-hidden rounded-full bg-white/35">
                <span className="block h-full bg-[#fd366e]" style={{ width: `${played}%` }} />
              </span>
            ))}
          </div>
        </div>
      </div>
      <div className="px-4 pt-4">
        <p className={cn(DISPLAY, 'text-[22px] leading-7')}>{t('One mountain, four skies')}</p>
        <p className="mt-1 text-[13px] text-white/60">{t('1080p, subtitles in 6 languages')}</p>
      </div>
      <div className="mt-4 px-4">
        {CHAPTERS.map(([picture, name, at], index) => (
          <div key={name} className="flex h-[60px] items-center gap-3">
            <Picture name={picture} className="h-11 w-[72px] rounded-lg" />
            <span className={cn('flex-1 text-[13px]', index === 1 ? 'font-medium' : 'text-white/70')}>{t(name)}</span>
            <span className={cn('text-[12px] tabular-nums', index === 1 ? 'text-[#fd366e]' : 'text-white/50')}>
              {at}
            </span>
          </div>
        ))}
      </div>
    </Screen>
  )
}

function Bubble({ mine, children }: { mine?: boolean; children: ReactNode }) {
  return (
    <span
      className={cn(
        'max-w-[196px] rounded-[18px] px-3.5 py-2 text-[14px] leading-[19px]',
        mine ? 'self-end rounded-ee-md bg-[#19191c] text-white' : 'self-start rounded-es-md bg-[#ededf0]',
      )}
    >
      {children}
    </span>
  )
}

function Chat() {
  const t = useT()
  return (
    <Screen className="bg-white text-[#19191c]" time="16:10">
      <div className="flex flex-col items-center gap-1 border-b border-[#ededf0] pt-12 pb-3">
        <span className="relative">
          <span className="flex size-11 items-center justify-center rounded-full bg-[#ffd9e4] text-[15px] font-semibold text-[#982042]">
            PT
          </span>
          <span className="absolute -end-0.5 -bottom-0.5 size-3.5 rounded-full border-[2.5px] border-white bg-[#10b981]" />
        </span>
        <span className="text-[13px] leading-4 font-semibold">Paige Turner</span>
        <ChevronLeft className="icon-no-rtl-flip absolute start-3 top-[62px] size-5" />
      </div>
      <div className="flex flex-1 flex-col gap-1.5 px-3.5 pt-4">
        <Bubble>{t('Hi! Can I swap dawn for the one with the stars?')}</Bubble>
        <Bubble mine>{t('Of course. One moment.')}</Bubble>
        <div className="my-1.5 flex w-[196px] items-center gap-2.5 self-end rounded-[18px] border border-[#e4e4e7] p-2">
          <Picture name="monitors" className="size-12 rounded-xl" />
          <span>
            <span className="block text-[13px] leading-[18px] font-medium">{t('Stars, 50 × 70')}</span>
            <span className="block text-[12px] leading-4 text-[#818186]">{t('Order updated')}</span>
          </span>
        </div>
        <Bubble>{t('Oh, it changed while I was looking at it')}</Bubble>
        <span className="flex h-[35px] w-[54px] items-center justify-center gap-1 rounded-[18px] rounded-es-md bg-[#ededf0]">
          <span className="size-1.5 rounded-full bg-[#56565c]" />
          <span className="size-1.5 rounded-full bg-[#818186]" />
          <span className="size-1.5 rounded-full bg-[#adadb0]" />
        </span>
      </div>
      <div className="px-3.5 pb-7">
        <span className="flex h-10 items-center rounded-full border border-[#d8d8db] px-4 text-[14px] text-[#97979b]">
          {t('Message')}
        </span>
      </div>
    </Screen>
  )
}

function AddressBar({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cn('absolute inset-x-3 bottom-6 z-10', className)}>
      <span className="flex h-11 items-center justify-center gap-1.5 rounded-full bg-white/90 text-[14px] text-[#19191c] shadow-[0_4px_18px_rgb(0_0_0/0.16)] backdrop-blur-lg">
        {children}
      </span>
    </div>
  )
}

function ShopPage() {
  const t = useT()
  return (
    <>
      <div className="flex items-center justify-between px-4 pt-13 pb-3">
        <span className="flex items-center gap-1.5 text-[14px] font-semibold">
          <ShopMark className="size-5" />
          Acme Prints
        </span>
        <span className="flex items-center gap-3">
          <ShoppingBag className="size-[18px]" strokeWidth={1.75} />
          <Menu className="size-[18px]" strokeWidth={1.75} />
        </span>
      </div>
      <Picture name="shop" className="h-[248px] w-full" />
      <div className="px-4 pt-4">
        <p className={cn(DISPLAY, 'text-[27px] leading-[1.08]')}>
          {t('One mountain,')}
          <br />
          {t('four skies')}
        </p>
        <div className="mt-3.5 flex items-center justify-between">
          <span className="text-[14px] text-[#56565c]">{t('Set of four, $148')}</span>
          <span className="flex h-9 items-center rounded-full bg-[#19191c] px-4 text-[13px] font-medium text-white">
            {t('Add to bag')}
          </span>
        </div>
      </div>
    </>
  )
}

function Shop() {
  return (
    <Screen className="bg-[#f7f5f2] text-[#19191c]" time="17:45">
      <ShopPage />
      <AddressBar>acme.store</AddressBar>
    </Screen>
  )
}

function Address() {
  const t = useT()
  return (
    <Screen className="bg-[#f7f5f2] text-[#19191c]" time="18:50">
      <ShopPage />
      <div className="absolute inset-0 bg-black/45" />
      <div className="absolute inset-x-0 bottom-0 z-10 rounded-t-[28px] bg-white px-5 pt-7 pb-9">
        <span className="flex size-11 items-center justify-center rounded-full bg-[#19191c] text-white">
          <Lock className="size-5" />
        </span>
        <p className={cn(DISPLAY, 'mt-3.5 text-[30px] leading-9')}>acme.store</p>
        <p className="mt-0.5 text-[14px] text-[#56565c]">{t('The connection is secure')}</p>
        <div className="mt-5 border-t border-[#ededf0] text-[13px]">
          {[
            ['Certificate', 'Valid, renews itself'],
            ['Encryption', 'TLS 1.3'],
            ['Registered', 'Today, for 1 year'],
          ].map(([name, value]) => (
            <span key={name} className="flex h-10 items-center justify-between border-b border-[#ededf0]">
              <span className="text-[#6c6c71]">{t(name)}</span>
              {t(value)}
            </span>
          ))}
        </div>
      </div>
    </Screen>
  )
}

const HOURS = [6, 4, 3, 3, 5, 9, 16, 26, 38, 47, 55, 61, 68, 64, 58, 60, 71, 83, 96, 90, 72, 49]
const PAGES = [
  ['/', '2,106'],
  ['/prints/four-skies', '1,284'],
  ['/checkout', '312'],
] as const

function Numbers() {
  const t = useT()
  return (
    <Screen className="bg-[#19191c] text-white" time="21:15">
      <div className="px-4 pt-14">
        <p className="text-[14px] text-white/60">{t('Visitors today')}</p>
        <p className={cn(DISPLAY, 'text-[50px] leading-[56px]')}>4,218</p>
      </div>
      <div className="mt-5 flex h-[112px] items-end gap-[3px] px-4">
        {HOURS.map((value, hour) => (
          <span
            key={hour}
            className={cn('flex-1 rounded-[2px]', hour === 18 ? 'bg-[#fd366e]' : 'bg-white/28')}
            style={{ height: `${value}%` }}
          />
        ))}
      </div>
      <div className="mt-2 flex justify-between px-4 text-[11px] text-white/45 tabular-nums">
        <span>00:00</span>
        <span>21:00</span>
      </div>
      <div className="mt-6 px-4 text-[13px]">
        <span className="flex h-1.5 gap-0.5 overflow-hidden rounded-full">
          <span className="w-[78%] bg-white" />
          <span className="w-[13%] bg-white/50" />
          <span className="flex-1 bg-white/25" />
        </span>
        <span className="mt-2 flex justify-between text-white/60">
          <span>
            <span className="text-white">78%</span> {t('people')}
          </span>
          <span>
            <span className="text-white">13%</span> {t('bots')}
          </span>
          <span>
            <span className="text-white">9%</span> {t('AI agents')}
          </span>
        </span>
      </div>
      <div className="mt-6 px-4 text-[13px]">
        {PAGES.map(([path, views]) => (
          <span key={path} className="flex h-10 items-center justify-between border-t border-white/10">
            <span className="font-mono text-[12px]">{path}</span>
            <span className="text-white/60 tabular-nums">{views}</span>
          </span>
        ))}
      </div>
    </Screen>
  )
}

/** Beep's own alert screen, in the app's colors. */
function Alert() {
  const t = useT()
  return (
    <Screen className="bg-[#19191c] text-[#ededf0]" time="3:00">
      <div className="relative mt-11 flex h-10 items-center justify-center pt-1 text-[15px] font-semibold">
        <ChevronLeft className="icon-no-rtl-flip absolute start-3 size-5" />
        {t('Firing')}
      </div>
      <div className="px-4 pt-3">
        <span className="flex gap-1.5 text-[12px] leading-5 font-medium">
          <span className="rounded-[5px] bg-[#ff453a]/16 px-1.5 text-[#ff453a]">{t('Firing')}</span>
          <span className="rounded-[5px] bg-[#d92d20] px-1.5 text-white">{t('Critical')}</span>
        </span>
        <p className={cn(DISPLAY, 'mt-2 text-[26px] leading-8')}>{t('Checkout is slow')}</p>
        <p className="text-[14px] text-[#c3c3c6]">Acme Prints</p>
        <div className="mt-5 rounded-[18px] bg-[#1d1d21] p-4 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.05)]">
          <p className="text-[13px] font-medium text-[#c3c3c6]">{t('Now · API latency')}</p>
          <p className={cn(DISPLAY, 'text-[40px] leading-[48px] text-[#ff453a]')}>2,410 ms</p>
          <p className="text-[13px] text-[#c3c3c6] tabular-nums">{t('peak 2,680 ms')}</p>
          <span className="relative mt-3.5 block h-1.5 overflow-hidden rounded-full bg-[#2d2d31]">
            <span className="block h-full w-[96%] rounded-full bg-[#ff453a]" />
            <span className="absolute inset-y-0 start-[80%] w-0.5 bg-[#ededf0]/50" />
          </span>
          <p className="mt-2.5 text-[13px] text-[#c3c3c6]">{t('Fires above 2,000 ms')}</p>
        </div>
        <span className="mt-3 flex h-11 items-center justify-center gap-2 rounded-full bg-[#2d2d31] text-[14px] font-medium">
          <Check className="size-4" />
          {t('Acknowledge')}
        </span>
        <p className="mt-3 text-center text-[12px] leading-4 text-[#97979b]">
          {t('If nobody does, Walter is next at 3:05')}
        </p>
      </div>
    </Screen>
  )
}

function Refused() {
  const t = useT()
  return (
    <Screen className="bg-white text-[#19191c]" time="4:10">
      <div className="mt-[150px] px-6">
        <p className="font-['Aeonik_Pro_Air','Aeonik_Pro',sans-serif] text-[118px] leading-[96px] tracking-[-0.05em]">
          403
        </p>
        <p className={cn(DISPLAY, 'mt-6 text-[22px]')}>{t('Forbidden')}</p>
        <p className="mt-1 text-[14px] leading-5 text-[#6c6c71]">
          {t('This request was refused before it reached the shop.')}
        </p>
      </div>
      <AddressBar>
        <span className="min-w-0 truncate px-4 font-mono text-[13px]">acme.store/wp-login.php</span>
      </AddressBar>
    </Screen>
  )
}

function Pull() {
  const t = useT()
  return (
    <Screen className="bg-[#0e0e10] text-white" time="5:35">
      <div className="px-4 pt-14">
        <p className="text-[13px] text-white/55">acme/shop #482</p>
        <p className={cn(DISPLAY, 'mt-1 text-[24px] leading-[29px]')}>{t('Retry checkout after a timeout')}</p>
        <span className="mt-3 flex items-center gap-1.5 text-[13px]">
          <span className="rounded-full bg-[#fd366e]/18 px-2.5 py-0.5 font-medium text-[#ff7a9f]">
            {t('Changes requested')}
          </span>
        </span>
      </div>
      <div className="mx-2.5 mt-5 rounded-[20px] bg-[#1d1d21] p-3.5">
        <span className="flex items-center gap-2 text-[13px] font-semibold">
          <MonoLogo name="appwrite" className="size-5 text-[#fd366e]" />
          Appwrite
          <span className="ms-auto rounded-[5px] bg-[#d92d20] px-1.5 text-[12px] leading-5 font-medium">
            {t('Critical')}
          </span>
        </span>
        <p className="mt-2.5 text-[13px] leading-[19px] text-white/80">
          {t('A retry gets a new key, so a slow bank charges the card twice. Reuse the order’s ID.')}
        </p>
        <div className="mt-3 overflow-hidden rounded-xl font-mono text-[12px] leading-7">
          <span className="block bg-[#ff453a]/16 px-3 text-[#ff8f88]">− key: randomUUID()</span>
          <span className="block bg-[#10b981]/16 px-3 text-[#5fe0b0]">+ key: order.$id</span>
        </div>
      </div>
      <div className="mx-4 mt-5 flex items-center justify-between border-t border-white/12 pt-4">
        <span className="text-[13px] leading-[18px] text-white/60">
          {t('Merge confidence')}
          <span className="block text-white">{t('Not yet')}</span>
        </span>
        <span className={cn(DISPLAY, 'text-[52px] leading-none')}>D</span>
      </div>
    </Screen>
  )
}

export const SCREENS: Record<BoardProductId, ComponentType> = {
  auth: SignIn,
  databases: Orders,
  storage: Library,
  functions: Receipt,
  messaging: LockScreen,
  videos: Film,
  realtime: Chat,
  sites: Shop,
  domains: Address,
  analytics: Numbers,
  monitors: Alert,
  firewall: Refused,
  reviews: Pull,
}
