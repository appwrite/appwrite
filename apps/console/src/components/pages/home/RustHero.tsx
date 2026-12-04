import { Link } from '@tanstack/react-router'
import { ArrowRight, Megaphone } from 'lucide-react'
import { Fragment, useCallback, useRef, useState } from 'react'
import { HeroConsoleFrame } from '@/components/pages/home/HeroConsoleFrame'
import { RustBenchmark } from '@/components/pages/home/RustBenchmark'
import {
  RustSparks,
  type RustSparksHandle,
} from '@/components/pages/home/RustSparks'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { McpIcon } from '@/components/global/shared/McpIcon'
import { Button } from '@/components/ui/button'
import { SpriteIcon } from '@/components/ui/sprite-icon'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useI18n } from '@/lib/i18n'
import { useT } from '@/lib/i18n/translate'

/** The post that tells the story of the move from PHP to Rust. */
const RUST_ANNOUNCEMENT_HREF = '/blog/post/appwrite-is-moving-from-php-to-rust'

/** The language's name stays in Latin script in every translation, so it can be picked out of the headline. */
const RUST = 'Rust'

/** A translation breaks the headline where it reads best, with a line feed. */
const HEADLINE = 'The fastest backend on the planet,\npowered by Rust'

/**
 * `/home3` hero: the homepage hero for the launch of Appwrite on Rust, lit in
 * rust (`data-home-accent` turns the page's light, see styles.css). A torch
 * crosses the word "Rust" and leaves it rusted metal; as it leaves the word
 * a strike of sparks bursts from it, the hero lights up, and the benchmark
 * against Supabase under the buttons starts its first run. Each run it
 * finishes throws a few more sparks off Appwrite's meter.
 */
export function RustHero() {
  const t = useT()
  const { catalog } = useI18n()
  const homeCopy = catalog.website.home
  const lines = t(HEADLINE).split('\n')
  /** The line that holds the word: on another line it is another element. */
  const rustLine = lines.findIndex((line) => line.includes(RUST))
  const rustRef = useRef<HTMLSpanElement>(null)
  const sparksRef = useRef<RustSparksHandle>(null)
  /** Whether the strike has landed. */
  const [ignited, setIgnited] = useState(false)
  const ignite = useCallback(() => setIgnited(true), [])

  // A finished run throws sparks from where Appwrite's meter stopped: the
  // wider its lead, the more of them.
  const celebrate = useCallback(
    (clientX: number, clientY: number, multiplier: number) => {
      sparksRef.current?.spray(
        clientX,
        clientY,
        Math.min(0.3 + multiplier / 20, 0.7),
      )
    },
    [],
  )

  return (
    <section
      data-home-accent="rust"
      data-ignited={ignited ? '' : undefined}
      className="relative isolate overflow-hidden border-b border-border bg-background"
    >
      {/* The pass belongs to the word it crosses: a language that moves the word to another line gets a pass of its own. */}
      <RustSparks
        key={rustLine}
        ref={sparksRef}
        originRef={rustRef}
        onIgnite={ignite}
      />

      <div className="relative z-[1] mx-auto flex w-full max-w-7xl flex-col items-center px-4 pb-0 pt-12 text-center sm:px-6 sm:pt-16">
        <Button
          variant="outline"
          size="sm"
          className="group h-7 rounded-full bg-background/70 px-3 text-[12px] backdrop-blur-sm"
          asChild
        >
          <MarketingSiteLink href={RUST_ANNOUNCEMENT_HREF}>
            <SpriteIcon icon={Megaphone} className="size-3.5" />
            <span className="text-[var(--brand-cta)]">{t('New')}</span>
            {t('Appwrite now runs on Rust')}
            <SpriteIcon
              icon={ArrowRight}
              className="size-3.5 transition-transform duration-200 group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5"
            />
          </MarketingSiteLink>
        </Button>

        {/* Sized from the viewport on large screens so the first line holds together. */}
        <h1 className="font-aeonik-pro mt-6 max-w-6xl pb-3 text-balance text-[38px] font-normal leading-[1.04] tracking-[-0.022em] text-foreground sm:text-[52px] lg:text-[clamp(56px,5.4vw,72px)]">
          {lines.map((line, lineIndex) => (
            <Fragment key={lineIndex}>
              {lineIndex > 0 ? <br /> : null}
              {line.split(RUST).map((part, partIndex) => (
                <Fragment key={partIndex}>
                  {partIndex > 0 ? (
                    <span ref={rustRef} className="rust-metal-text">
                      {RUST}
                    </span>
                  ) : null}
                  {part}
                </Fragment>
              ))}
            </Fragment>
          ))}
          <span aria-hidden="true" className="heading-cursor" />
        </h1>

        <p className="mx-auto mt-6 max-w-4xl text-[15px] leading-6 text-muted-foreground sm:text-[16px] sm:leading-7">
          {t(
            'Every Appwrite service is now written in Rust, so the same API answers faster on less hardware.',
          )}
          <br />
          {homeCopy.heroDescriptionLineTwo}
        </p>

        <div className="mt-7 flex flex-wrap items-center justify-center gap-2">
          <Button
            variant="brandCta"
            size="lg"
            className="h-10 text-[14px]"
            asChild
          >
            <Link
              to="/sign-up"
              search={{ redirect: '/' }}
              {...analyticsAttrs('home-start-project')}
            >
              {homeCopy.startProject}
            </Link>
          </Button>
          <Button
            variant="outline"
            size="lg"
            className="h-10 text-[14px]"
            asChild
          >
            <MarketingSiteLink
              href="/docs"
              {...analyticsAttrs('home-view-docs')}
            >
              {homeCopy.viewDocs}
            </MarketingSiteLink>
          </Button>
        </div>
      </div>

      <RustBenchmark ready={ignited} onFinish={celebrate} />

      <div className="relative z-[1] mt-8 flex justify-center sm:mt-10">
        <div className="inline-flex items-center gap-1.5 rounded-full border border-border bg-background/80 px-3 py-1 text-[12px] text-muted-foreground backdrop-blur-sm">
          <McpIcon className="size-3.5" />
          <span>{homeCopy.mcpIncluded}</span>
        </div>
      </div>

      {/* The hero's light is one tone: a forge, wide and low behind the Console. */}
      <div className="relative">
        <div
          className="rust-hero-light rust-hero-forge pointer-events-none absolute left-1/2 top-0 z-0 h-[46rem] w-[100rem] -translate-x-1/2 -translate-y-[44%] bg-[radial-gradient(ellipse_at_center,rgb(var(--rust-ember)/0.3)_0%,rgb(var(--rust-glow)/0.14)_34%,transparent_70%)]"
          aria-hidden
        />
        <HeroConsoleFrame />
      </div>
    </section>
  )
}
