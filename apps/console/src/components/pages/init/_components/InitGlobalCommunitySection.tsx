import { Digits } from '@/components/global/shared/Dollars'
import { createClientOnlyFn } from '@tanstack/react-start'
import { lazy, Suspense, useCallback, useEffect, useState } from 'react'
import { useT } from '@/lib/i18n/translate'
import { useInitPresenceActivity } from '@/lib/init/init-presence-context'
import { buildInitExploringGlobeActivity } from '@/lib/init/init-presence-activity'
import { INIT_GLOBE_SECTION_ID } from '@/lib/init/init-section-ids'
import type { InitCommunityCountry } from '@/lib/init/types'
import { formatInitCappedCount } from '@/lib/init/presence'
import { cn } from '@/lib/utils'

const loadInitCommunityGlobe = createClientOnlyFn(() =>
  import('./InitCommunityGlobe.client').then((m) => ({
    default: m.InitCommunityGlobe,
  })),
)

const LazyInitCommunityGlobe = lazy(() => loadInitCommunityGlobe()!)

function InitGlobePresenceStats({
  countries,
  developerCount,
  developerCountCapped = false,
  isLive,
  className,
}: {
  countries: InitCommunityCountry[]
  developerCount: number
  developerCountCapped?: boolean
  isLive: boolean
  className?: string
}) {
  const t = useT()
  const countryCount = countries.length
  const developers =
    developerCount > 0
      ? developerCount
      : countries.reduce((total, country) => total + country.count, 0)

  if (countryCount === 0 && developers === 0) return null

  return (
    <div
      className={cn(
        'pointer-events-none flex items-center gap-2 rounded-lg border border-border/80 bg-background/85 px-2.5 py-1.5 shadow-sm backdrop-blur-sm',
        className,
      )}
    >
      {isLive ? (
        <span className="relative flex size-2 shrink-0" aria-hidden>
          <span className="absolute inline-flex size-full animate-ping rounded-full bg-green-500/60 opacity-75" />
          <span className="relative inline-flex size-2 rounded-full bg-green-500" />
        </span>
      ) : null}
      <p className="text-[12px] tabular-nums text-foreground">
        {countryCount > 0 ? (
          <>
            <span className="font-semibold"><Digits>{countryCount.toLocaleString('en-US')}</Digits></span>
            <span className="text-muted-foreground">
              {' '}
              {countryCount === 1 ? t('country') : t('countries')}
            </span>
          </>
        ) : null}
        {countryCount > 0 && developers > 0 ? (
          <span className="text-muted-foreground"> · </span>
        ) : null}
        {developers > 0 ? (
          <>
            <span className="font-semibold">
              {formatInitCappedCount(developers, developerCountCapped)}
            </span>
            <span className="text-muted-foreground"> {t('online')}</span>
          </>
        ) : null}
      </p>
      {isLive ? <span className="sr-only">{t('Live presence')}</span> : null}
    </div>
  )
}

function InitCommunityGlobeMount({
  countries,
  className,
  electric,
}: {
  countries: InitCommunityCountry[]
  className?: string
  electric?: boolean
}) {
  const [mounted, setMounted] = useState(false)

  useEffect(() => {
    setMounted(true)
  }, [])

  if (!mounted) {
    return (
      <div
        className={cn(
          'relative mx-auto w-full max-w-[min(100%,44rem)] overflow-hidden aspect-[100/55] sm:max-w-[min(100%,52rem)] lg:max-w-[min(100%,60rem)] xl:max-w-[min(100%,68rem)]',
          className,
        )}
        aria-hidden
      >
        <div className="absolute inset-x-0 top-0 aspect-square w-full bg-[radial-gradient(ellipse_at_center,color-mix(in_srgb,var(--foreground)_5%,transparent)_0%,transparent_68%)]" />
      </div>
    )
  }

  return (
    <Suspense fallback={null}>
      <LazyInitCommunityGlobe
        countries={countries}
        className={className}
        electric={electric}
      />
    </Suspense>
  )
}

type InitGlobalCommunitySectionProps = {
  /** Init 5: the globe wears the hero's light. */
  electric?: boolean
  countries: InitCommunityCountry[]
  developerCount: number
  developerCountCapped?: boolean
  isLive: boolean
  isAuthenticated: boolean
}

export function InitGlobalCommunitySection({
  electric = false,
  countries,
  developerCount,
  developerCountCapped = false,
  isLive,
  isAuthenticated,
}: InitGlobalCommunitySectionProps) {
  const t = useT()
  const { setTransientActivity } = useInitPresenceActivity()
  const globeActivity = buildInitExploringGlobeActivity()

  const handleGlobeSectionEnter = useCallback(() => {
    setTransientActivity(globeActivity)
  }, [globeActivity, setTransientActivity])

  const handleGlobeSectionLeave = useCallback(() => {
    setTransientActivity(null)
  }, [setTransientActivity])

  return (
    <div className="relative">
      <div className="relative overflow-hidden">
        <section
          id={INIT_GLOBE_SECTION_ID}
          className="relative px-4 pt-6 sm:px-6 sm:pt-8"
          onMouseEnter={handleGlobeSectionEnter}
          onMouseLeave={handleGlobeSectionLeave}
        >
          <div className="relative z-10 mx-auto flex w-full max-w-2xl flex-col items-center space-y-3 text-center">
            <div className="space-y-2">
              <h3 className="text-[15px] font-semibold text-foreground">
                {t('Developers joining from every corner of the world')}
              </h3>
              <p className="mx-auto max-w-xl text-[13px] leading-relaxed text-muted-foreground">
                {t('Init brings developers together to connect through a shared passion for code and open source. Watch the globe light up as builders tune in live from around the globe.')}
              </p>
            </div>

            {!isAuthenticated ? (
              <p className="text-[12px] text-muted-foreground">
                {t('Sign in to share your location and appear on the globe.')}
              </p>
            ) : null}
          </div>

          <div className="relative z-20 -mt-6 w-full sm:-mt-10 lg:-mt-14">
            <InitCommunityGlobeMount
              countries={countries}
              className="w-full"
              electric={electric}
            />
            <InitGlobePresenceStats
              countries={countries}
              developerCount={developerCount}
              developerCountCapped={developerCountCapped}
              isLive={isLive}
              className="absolute bottom-4 start-3 z-30 sm:bottom-5 sm:start-4"
            />
          </div>
        </section>

        <div
          className="pointer-events-none absolute inset-x-0 bottom-0 z-10"
          aria-hidden
        >
          <div className="h-32 w-full bg-gradient-to-b from-transparent to-background sm:h-40 lg:h-48" />
        </div>
      </div>

      <div className="w-full border-t border-border bg-background" aria-hidden />
    </div>
  )
}
