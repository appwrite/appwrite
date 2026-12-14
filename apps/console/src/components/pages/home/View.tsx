import { Link } from '@tanstack/react-router'
import {
  ArrowRight,
  BadgeCheck,
  ChevronRight,
  DatabaseBackup,
  Globe2,
  HeartPulse,
  LockKeyhole,
  Pentagon,
  Megaphone,
  Scale,
  ShieldCheck,
} from 'lucide-react'
import { useEffect, useMemo } from 'react'
import { AiSection } from '@/components/pages/home/AiSection'
import { InitSection } from '@/components/pages/home/InitSection'
import { NetworkSection } from '@/components/pages/home/NetworkSection'
import { PricingSection } from '@/components/pages/home/PricingSection'
import { ScaleSection } from '@/components/pages/home/ScaleSection'
import { HomeSoftLights } from '@/components/pages/home/HomeSoftLights'
import { HomeHashScroll } from '@/components/pages/home/HomeHashScroll'
import { TestimonialsSection } from '@/components/pages/home/TestimonialsSection'
import { ConsoleSection } from '@/components/pages/home/ConsoleSection'
import { FactoryHero } from '@/components/pages/home/FactoryHero'
import { HomeAgentZeroFlow } from '@/components/pages/home/HomeAgentZeroFlow'
import { ProductBoardSection } from '@/components/pages/home/ProductBoardSection'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { Button } from '@/components/ui/button'
import { SpriteIcon } from '@/components/ui/sprite-icon'
import {
  HOME_HERO_TEST,
  claimAbTestExposure,
  getAbTestControl,
  getAbTestReportedId,
  useAbTestOverride,
} from '@/lib/ab-tests'
import { setAnalyticsPageProps } from '@/lib/analytics'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useAnalytics } from '@/hooks/use-analytics'
import { getEnglishCatalog, useI18n } from '@/lib/i18n'
import {
  HOME_HERO_DARK_SRC,
  HOME_HERO_DARK_SRCSET,
  HOME_HERO_LIGHT_SRC,
  HOME_HERO_LIGHT_SRCSET,
  HOME_HERO_SIZES,
} from './head'

const HOME_COPY = getEnglishCatalog().website.home

const frameworkTools = [
  { name: HOME_COPY.frameworkTools.react, icon: '/icons/react.svg', href: '/docs/quick-starts/react' },
  { name: HOME_COPY.frameworkTools.tanstackStart, icon: '/icons/tanstack.svg', href: '/docs/quick-starts/tanstack-start' },
  { name: HOME_COPY.frameworkTools.nextjs, icon: '/icons/nextjs.svg', href: '/docs/quick-starts/nextjs' },
  { name: HOME_COPY.frameworkTools.vue, icon: '/icons/vue.svg', href: '/docs/quick-starts/vue' },
  { name: HOME_COPY.frameworkTools.sveltekit, icon: '/icons/svelte.svg', href: '/docs/quick-starts/sveltekit' },
  { name: HOME_COPY.frameworkTools.android, icon: '/icons/android.svg', href: '/docs/quick-starts/android' },
  { name: HOME_COPY.frameworkTools.ios, icon: '/icons/apple.svg', href: '/docs/quick-starts/apple' },
  { name: HOME_COPY.frameworkTools.flutter, icon: '/icons/flutter.svg', href: '/docs/quick-starts/flutter' },
  { name: HOME_COPY.frameworkTools.claude, icon: '/icons/claude.svg', href: '/docs/tooling/ai/agents/claude-code' },
  { name: HOME_COPY.frameworkTools.chatgpt, icon: '/icons/chatgpt.svg', href: '/docs/tooling/ai/agents/chatgpt' },
  { name: HOME_COPY.frameworkTools.grokBuild, icon: '/icons/grok-build.svg', href: '/docs/tooling/ai/agents/grok-build' },
  { name: HOME_COPY.frameworkTools.lovable, icon: '/icons/lovable.svg', href: '/docs/tooling/ai/vibe-coding/lovable' },
  { name: HOME_COPY.frameworkTools.opencode, icon: '/icons/opencode.svg', href: '/docs/tooling/ai/agents/opencode' },
  { name: HOME_COPY.frameworkTools.bun, icon: '/icons/bun.svg', href: '/docs/products/functions/runtimes' },
] as const

type HomeCopy = ReturnType<typeof getEnglishCatalog>['website']['home']

function getSecurityItems(homeCopy: HomeCopy) {
  const items = homeCopy.securityItems

  return [
    {
      id: 'ddos',
      title: items.ddosTitle,
      description: items.ddosDescription,
      icon: ShieldCheck,
    },
    {
      id: 'encryption',
      title: items.encryptionTitle,
      description: items.encryptionDescription,
      icon: LockKeyhole,
    },
    {
      id: 'abuse',
      title: items.abuseTitle,
      description: items.abuseDescription,
      icon: BadgeCheck,
    },
    {
      id: 'migrations',
      title: items.migrationsTitle,
      description: items.migrationsDescription,
      icon: DatabaseBackup,
    },
    {
      id: 'gdpr',
      title: items.gdprTitle,
      description: items.gdprDescription,
      icon: Globe2,
    },
    {
      id: 'soc2',
      title: items.soc2Title,
      description: items.soc2Description,
      icon: Pentagon,
    },
    {
      id: 'hipaa',
      title: items.hipaaTitle,
      description: items.hipaaDescription,
      icon: HeartPulse,
    },
    {
      id: 'ccpa',
      title: items.ccpaTitle,
      description: items.ccpaDescription,
      icon: Scale,
    },
  ] as const
}

/** `factory` swaps the dashboard hero for the 3D software factory. */
export type HomeVariant = 'default' | 'factory'

type HeroTitleVariant = keyof HomeCopy['heroTitleVariants']

function getHeroTitle(homeCopy: HomeCopy, hero: string) {
  const title = homeCopy.heroTitleVariants[hero as HeroTitleVariant]
  return title
    ? [title.lineOne, title.lineTwo]
    : [homeCopy.heroTitleLineOne, homeCopy.heroTitleLineTwo]
}

/**
 * The hero title of the homepage test (`HOME_HERO_TEST`): a variant picked in
 * Debug → A/B tests, else the guest's (from the `/` loader), else control. A
 * guest in the test reports the exposure once per session, and every event the
 * page sends carries the test and variant.
 */
function useHomeHero(assigned: string | undefined) {
  const override = useAbTestOverride(HOME_HERO_TEST.id)
  const hero = override ?? assigned ?? getAbTestControl(HOME_HERO_TEST)
  const { track } = useAnalytics()

  useEffect(() => {
    if (!assigned) return
    const experiment = getAbTestReportedId(HOME_HERO_TEST)
    if (experiment === 'none') return
    setAnalyticsPageProps({ experiment, variant: hero })
    return () => setAnalyticsPageProps(null)
  }, [assigned, hero])

  useEffect(() => {
    if (!assigned || !claimAbTestExposure(HOME_HERO_TEST)) return
    // Plausible groups custom events by `action`, not by name.
    track('Experiment Exposed', {
      action: 'experiment-exposed',
      experiment: HOME_HERO_TEST.id,
      variant: assigned,
    })
  }, [assigned, track])

  return hero
}

export function View({
  variant = 'default',
  hero: assignedHero,
}: {
  variant?: HomeVariant
  /** The guest's `HOME_HERO_TEST` variant; only `/` runs the test. */
  hero?: string
}) {
  const { catalog } = useI18n()
  const homeCopy = catalog.website.home
  const factory = variant === 'factory'
  const hero = useHomeHero(assignedHero)
  const [heroTitleLineOne, heroTitleLineTwo] = getHeroTitle(homeCopy, hero)
  const securityItems = useMemo(
    () => getSecurityItems(homeCopy),
    [homeCopy],
  )

  return (
    <>
      <HomeHashScroll />
        {factory ? (
          <FactoryHero />
        ) : (
          <section className="relative isolate overflow-hidden border-b border-border bg-background">
            <HomeSoftLights variant="home" />
            <div className="relative z-[1] mx-auto flex w-full max-w-7xl flex-col items-center px-4 pb-0 pt-14 text-center sm:px-6 sm:pt-20">
              <Button
                variant="outline"
                size="sm"
                className="group h-7 rounded-full bg-background/70 px-3 text-[12px] backdrop-blur-sm"
                asChild
              >
                <MarketingSiteLink href="/init">
                  <SpriteIcon icon={Megaphone} className="size-3.5" />
                  <span className="text-[var(--brand-cta)]">{homeCopy.announcementNew}</span>
                  {homeCopy.announcementText}
                  <SpriteIcon
                    icon={ArrowRight}
                    className="size-3.5 transition-transform duration-200 group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5"
                  />
                </MarketingSiteLink>
              </Button>

              <h1 className="font-aeonik-pro text-gradient-brand mt-6 max-w-6xl text-balance text-[48px] font-normal leading-[1.04] tracking-[-0.022em] lg:text-[76px]">
                {heroTitleLineOne}
                <br />
                {heroTitleLineTwo}
                <span aria-hidden="true" className="heading-cursor" />
              </h1>

              <p className="mx-auto mt-7 max-w-4xl text-[15px] leading-6 text-muted-foreground sm:text-[16px] sm:leading-7">
                {homeCopy.heroDescriptionLineOne}
                <br />
                {homeCopy.heroDescriptionLineTwo}
              </p>

              <div className="mt-8 flex flex-wrap items-center justify-center gap-2">
                <Button variant="brandCta" size="lg" className="h-10 text-[14px]" asChild>
                  <Link
                    to="/sign-up"
                    search={{ redirect: '/' }}
                    {...analyticsAttrs('home-start-project')}
                  >
                    {homeCopy.startProject}
                  </Link>
                </Button>
                <Button variant="outline" size="lg" className="h-10 text-[14px]" asChild>
                  <MarketingSiteLink
                    href="/docs"
                    {...analyticsAttrs('home-view-docs')}
                  >
                    {homeCopy.viewDocs}
                  </MarketingSiteLink>
                </Button>
              </div>
            </div>

            <div className="relative z-[1] mt-10 flex justify-center px-4 sm:mt-12">
              <HomeAgentZeroFlow />
            </div>

            <div className="relative z-[1] mt-8 w-full sm:mt-10">
              <div className="mx-auto w-full max-w-full px-3 sm:max-w-[min(100vw-3rem,84rem)] sm:px-6 lg:max-w-[min(100vw-4rem,88rem)]">
                <div className="relative isolate z-[1] flex w-full flex-col overflow-hidden rounded-t-[20px] border-x-2 border-t-2 border-b-0 border-muted-foreground/8 bg-muted-foreground/[0.035] px-1.5 pb-0 pt-1 sm:rounded-t-[28px] sm:px-4 dark:border-muted/30 dark:bg-muted/10">
                  <div className="relative z-10 flex h-8 shrink-0 items-center gap-2 text-start sm:h-10">
                    <div className="ms-1.5 flex items-center gap-1.5 sm:ms-2" aria-hidden>
                      <span className="size-2 rounded-full bg-muted-foreground/30 sm:size-2.5" />
                      <span className="size-2 rounded-full bg-muted-foreground/30 sm:size-2.5" />
                      <span className="size-2 rounded-full bg-muted-foreground/30 sm:size-2.5" />
                    </div>
                    <div className="ms-1.5 flex min-w-0 items-center gap-1.5 pe-2 text-[11px] text-muted-foreground sm:ms-2 sm:pe-4 sm:text-[12px]">
                      <span className="font-medium text-foreground">
                        {homeCopy.heroPreviewWorkspace}
                      </span>
                      <SpriteIcon icon={ChevronRight} className="size-3" />
                      <span className="truncate">
                        {homeCopy.heroPreviewOrganization}
                      </span>
                      <SpriteIcon icon={ChevronRight} className="size-3" />
                      <span className="truncate">{homeCopy.heroPreviewProject}</span>
                    </div>
                  </div>
                  <div className="relative z-10 aspect-[148/65] w-full overflow-hidden">
                    <img
                      src={HOME_HERO_LIGHT_SRC}
                      srcSet={HOME_HERO_LIGHT_SRCSET}
                      sizes={HOME_HERO_SIZES}
                      alt={homeCopy.heroImageAlt}
                      width={1920}
                      height={1234}
                      loading="lazy"
                      decoding="async"
                      className="block h-full w-full rounded-t-md object-cover object-top opacity-95 sm:rounded-t-lg dark:hidden"
                    />
                    <img
                      src={HOME_HERO_DARK_SRC}
                      srcSet={HOME_HERO_DARK_SRCSET}
                      sizes={HOME_HERO_SIZES}
                      alt={homeCopy.heroImageAlt}
                      width={1920}
                      height={1234}
                      fetchPriority="high"
                      decoding="async"
                      className="hidden h-full w-full rounded-t-md object-cover object-top opacity-95 sm:rounded-t-lg dark:block"
                    />
                  </div>
                </div>
              </div>
            </div>
          </section>
        )}

        <InitSection />

        <section className="border-b border-border bg-background py-14 sm:py-16">
          <div className="mx-auto w-full max-w-6xl px-4 text-center sm:px-6">
            <h2 className="font-aeonik-pro text-[16px] font-normal tracking-tight text-foreground sm:text-[18px]">
              {homeCopy.toolsHeading}
              <span aria-hidden="true" className="heading-cursor" />
            </h2>

            <div className="mx-auto mt-8 flex max-w-5xl flex-wrap items-center justify-center gap-x-8 gap-y-7 sm:gap-x-10">
              {frameworkTools.map((tool) => (
                <MarketingSiteLink
                  key={tool.name}
                  href={tool.href}
                  aria-label={tool.name}
                  className="home-tool-link group"
                >
                  <img
                    src={tool.icon}
                    alt=""
                    className="home-tool-logo"
                  />
                </MarketingSiteLink>
              ))}
            </div>
          </div>
        </section>

        {/* Top customer logos - hidden for now. Restore from git history when needed. */}

        <ProductBoardSection />

        <AiSection />

        {factory ? <ConsoleSection /> : null}

        <TestimonialsSection />

        <section className="border-t border-border bg-background py-16 sm:py-20">
          <div className="mx-auto w-full max-w-7xl px-4 sm:px-6">
            <div className="mx-auto max-w-5xl text-center">
              <h2 className="font-aeonik-pro mx-auto max-w-5xl text-balance text-[36px] font-normal leading-none tracking-tight text-foreground sm:text-[44px]">
                {homeCopy.securityHeading}
                <span aria-hidden="true" className="heading-cursor" />
              </h2>
              <p className="mx-auto mt-5 max-w-2xl text-balance text-[14px] leading-6 text-muted-foreground sm:text-[15px] sm:leading-7">
                {homeCopy.securityDescription}
              </p>
            </div>

            <div className="mt-10 grid overflow-hidden rounded-xl border border-border bg-card/45 sm:grid-cols-2 lg:grid-cols-4">
              {securityItems.map((item) => {
                const Icon = item.icon

                return (
                  <article
                    key={item.id}
                    className="home-security-card group"
                  >
                    <div className="flex flex-col gap-3">
                      <span className="home-security-icon">
                        <SpriteIcon
                          icon={Icon}
                          className="size-3.5 text-[var(--brand-cta)]"
                        />
                      </span>
                      <div>
                        <h3 className="text-[14px] font-semibold text-foreground">
                          {item.title}
                        </h3>
                        <p className="mt-2 text-pretty text-[13px] leading-5 text-muted-foreground">
                          {item.description}
                        </p>
                      </div>
                    </div>
                  </article>
                )
              })}
            </div>
          </div>
        </section>

        <NetworkSection />

        <ScaleSection />

        <PricingSection />
    </>
  )
}
