import { useMemo, useState } from 'react'
import { Link } from '@tanstack/react-router'
import {
  ArrowUpRight,
  BellOff,
  BellRing,
  ChartColumn,
  Check,
  VolumeX,
  X,
  type LucideIcon,
} from 'lucide-react'
import { BEEP_ICON_SRC } from '@/components/global/shared/BeepPromotion'
import { BeepPush } from '@/components/pages/products/features/beep/BeepArtParts'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { sdk } from '@/lib/appwrite/sdk'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { Digits } from '@/components/global/shared/Dollars'
import { useT } from '@/lib/i18n/translate'
import {
  BEEP_APP_STORE_URL,
  BEEP_GOOGLE_PLAY_URL,
  BEEP_INSTALL_URL,
} from '@/lib/notifications/beep-links'

const HIGHLIGHTS: ReadonlyArray<{
  icon: LucideIcon
  title: string
  description: string
}> = [
  {
    icon: BellRing,
    title: 'A push when a monitor fires',
    description:
      'Usage and budget monitors, plus HTTP, DNS, TCP and SMTP checks. Acknowledge, snooze or mute right from the push.',
  },
  {
    icon: ChartColumn,
    title: 'Every project at a glance',
    description:
      'Requests, bandwidth, storage, executions and compute over 24 hours, 7 or 30 days.',
  },
  {
    icon: BellOff,
    title: 'Snooze during an incident',
    description:
      "Quiet an organization's pushes while you fix things, from a push or the app icon.",
  },
]

const PUSH_ACTIONS: ReadonlyArray<{ label: string; icon: LucideIcon }> = [
  { label: 'Acknowledge', icon: Check },
  { label: 'Snooze 1 hour', icon: BellOff },
  { label: 'Mute this monitor', icon: VolumeX },
]

const STORES = [
  ['App Store', BEEP_APP_STORE_URL, 'beep-header-promo-app-store'],
  ['Google Play', BEEP_GOOGLE_PLAY_URL, 'beep-header-promo-google-play'],
] as const

/**
 * The Appwrite Beep sheet, opened from the header phone: a push as it lands,
 * what Beep does, and the ways to install it.
 */
export function BeepInfo({
  open,
  onOpenChange,
  onDismiss,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Takes the phone out of the header for good. */
  onDismiss: () => void
}) {
  const t = useT()
  const { features } = useConsoleProfile()
  const [qrFailed, setQrFailed] = useState(false)
  const qrUrl = useMemo(
    () =>
      // `/beep` sends each phone to its own store.
      sdk.forConsole.avatars.getQR({
        text: BEEP_INSTALL_URL,
        size: 240,
        margin: 0,
      }),
    [],
  )
  const close = () => onOpenChange(false)

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        showCloseButton={false}
        disableAutoFocus
        className="gap-0 overflow-hidden p-0 sm:max-w-[600px]"
      >
        <div className="relative flex h-[244px] items-center justify-center overflow-hidden border-b border-border bg-muted/40 bg-[radial-gradient(70%_90%_at_50%_0%,rgb(253_54_110/0.14),transparent_70%)]">
          <div
            aria-hidden
            className="w-[300px] duration-500 animate-in fade-in-0 slide-in-from-top-3"
          >
            <BeepPush
              title={
                <span dir="ltr">
                  [Critical] Egress spike on storefront-prod
                </span>
              }
              body={
                <span dir="ltr">
                  <Digits>
                    6.2 GB &gt; 5 GB · storefront-prod · Acme Inc · Frankfurt
                  </Digits>
                </span>
              }
              time="just now"
            />
            <div className="mt-2 overflow-hidden rounded-[1.1rem] border border-border/70 bg-background/90 shadow-[0_10px_30px_-18px_rgb(0_0_0/0.45)] backdrop-blur dark:bg-card/90">
              {PUSH_ACTIONS.map(({ label, icon: Icon }) => (
                <span
                  key={label}
                  className="flex items-center justify-between border-b border-border/70 px-3.5 py-2 text-[11.5px] text-foreground last:border-b-0"
                >
                  {t(label)}
                  <Icon className="size-3.5 text-muted-foreground" />
                </span>
              ))}
            </div>
          </div>
          <button
            type="button"
            aria-label={t('Close')}
            className="absolute end-3 top-3 flex size-8 items-center justify-center rounded-md bg-background/80 text-muted-foreground backdrop-blur-sm transition-colors hover:bg-background hover:text-foreground"
            onClick={close}
          >
            <X className="size-4" aria-hidden />
          </button>
        </div>

        <DialogHeader className="flex-row items-center gap-3 space-y-0 px-6 pt-6 pb-4 text-start">
          <img
            src={BEEP_ICON_SRC}
            alt=""
            width={40}
            height={40}
            className="size-10 shrink-0 rounded-[11px] ring-1 ring-black/5 dark:ring-white/10"
          />
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <DialogTitle>Appwrite Beep</DialogTitle>
              <Badge variant="info" className="text-[10px] shrink-0">
                {t('New')}
              </Badge>
            </div>
            <DialogDescription className="mt-1 text-[13px]">
              {t('The free Appwrite Cloud app for iPhone, iPad and Android.')}
              {features.beep ? (
                <>
                  {' '}
                  <Link
                    to="/products/$productId"
                    params={{ productId: 'beep' }}
                    className="font-medium text-foreground underline-offset-4 hover:underline"
                    {...analyticsAttrs('beep-header-promo-learn-more')}
                    onClick={close}
                  >
                    {t('Learn more')}
                  </Link>
                </>
              ) : null}
            </DialogDescription>
          </div>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="flex gap-6 px-6 py-5">
          <ul className="min-w-0 flex-1 space-y-3.5">
            {HIGHLIGHTS.map(({ icon: Icon, title, description }) => (
              <li key={title} className="flex items-start gap-3">
                <div className="flex size-8 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
                  <Icon className="size-4" aria-hidden />
                </div>
                <div className="min-w-0">
                  <p className="text-[13px] font-medium text-foreground">
                    {t(title)}
                  </p>
                  <p className="mt-0.5 text-[12px] leading-relaxed text-muted-foreground">
                    {t(description)}
                  </p>
                </div>
              </li>
            ))}
          </ul>
          {/* A code to scan is for a desktop; on a phone the store buttons do. */}
          {qrFailed ? null : (
            <div className="hidden w-[136px] shrink-0 flex-col items-center text-center sm:flex">
              <div className="rounded-lg border border-border bg-white p-2">
                <img
                  src={qrUrl}
                  alt=""
                  width={112}
                  height={112}
                  className="size-28"
                  onError={() => setQrFailed(true)}
                />
              </div>
              <p className="mt-2.5 text-[13px] font-medium text-foreground">
                {t('Scan to install')}
              </p>
              <p className="mt-0.5 text-[12px] leading-relaxed text-muted-foreground">
                {t('Sign in with your Console account.')}
              </p>
            </div>
          )}
        </div>
        <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:items-center">
          <Button
            type="button"
            variant="ghost"
            className="sm:me-auto"
            onClick={() => {
              close()
              onDismiss()
            }}
            {...analyticsAttrs('beep-header-promo-dismiss')}
          >
            {t('Not now')}
          </Button>
          {STORES.map(([label, href, action]) => (
            <Button key={action} asChild variant="outline">
              <a
                href={href}
                target="_blank"
                rel="noopener noreferrer"
                {...analyticsAttrs(action)}
              >
                {label}
                <ArrowUpRight aria-hidden className="size-3.5" />
              </a>
            </Button>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  )
}
