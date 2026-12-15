'use client'

import { lazy, Suspense, useRef } from 'react'
import { ArrowRight } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { McpIcon } from '@/components/global/shared/McpIcon'
import { ProductAvatarsList } from '@/components/global/shared/ProductAvatarsList'
import { getHomeMcpStackAvatarItems, getOfficialPlugins, type HomePluginConfig } from '@/lib/config/ide'
import { AiChatSoftLight, AiTileSoftLight } from '@/components/pages/home/HomeSoftLights'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { PUBLIC_ICON_MUTED_CLASSES } from '@/lib/public-icon-classes'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { useIntersectionVisible } from '@/hooks/use-intersection-visible'

const OFFICIAL_PLUGINS = getOfficialPlugins()

/** Setup for the hosted Appwrite MCP server (OAuth sign-in, nothing to install). */
const MCP_DOCS_HREF = '/docs/tooling/ai/mcp-servers'

const LazyAiAgentWorkspace = lazy(async () => {
  const module = await import('@/components/pages/home/AiCodingChatVisual')
  return { default: module.AiAgentWorkspace }
})

type PluginTileBadge = {
  label: string
  variant: 'info' | 'inactive'
}

function PluginTile({
  plugin,
  href,
  badges,
}: {
  plugin: Pick<HomePluginConfig, 'id' | 'name' | 'iconPath'>
  href: string
  badges: PluginTileBadge[]
}) {
  const t = useT()

  return (
    <MarketingSiteLink
      href={href}
      className="group flex items-center gap-3 rounded-lg border border-border bg-background/60 px-3 py-2.5 transition-colors hover:bg-accent/15"
    >
      <span className="flex size-8 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40">
        <img
          src={plugin.iconPath}
          alt=""
          className={cn('size-4 object-contain', PUBLIC_ICON_MUTED_CLASSES)}
        />
      </span>
      <span className="min-w-0 flex-1 text-[13px] font-medium text-foreground">
        {plugin.name}
      </span>
      <span className="flex shrink-0 flex-wrap items-center justify-end gap-1">
        {badges.map((badge) => (
          <Badge
            key={badge.label}
            variant={badge.variant}
            className="text-[10px]"
          >
            {t(badge.label)}
          </Badge>
        ))}
      </span>
    </MarketingSiteLink>
  )
}

function MoreIntegrationsIcons() {
  const t = useT()

  return (
    <ProductAvatarsList
      items={getHomeMcpStackAvatarItems()}
      ariaLabel={t('Integrations')}
    />
  )
}

function AiPluginsSection() {
  const t = useT()
  return (
    <div className="relative mt-10 overflow-visible pb-4 lg:mt-12">
      <div className="relative mx-auto max-w-4xl py-8">
        <AiTileSoftLight tone="plugins" align="center" />
        <div className="relative space-y-1.5 text-center">
          <h3 className="font-aeonik-pro text-[16px] font-normal text-foreground sm:text-[18px]">
            {t('Works great with your favorite agents')}
          </h3>
        </div>
        <div className="relative mt-6 grid grid-cols-1 gap-2 sm:grid-cols-3">
          {OFFICIAL_PLUGINS.map((plugin) => (
            <PluginTile
              key={plugin.id}
              plugin={plugin}
              href={plugin.docsUrl}
              badges={[{ label: 'Official', variant: 'info' }]}
            />
          ))}
        </div>
        <div className="relative mt-4 flex justify-center">
          <MoreIntegrationsIcons />
        </div>
      </div>
    </div>
  )
}

/** One quiet link to connecting an agent through the hosted MCP server. */
function McpCta() {
  const t = useT()
  return (
    <div className="flex justify-center pt-4">
      <MarketingSiteLink
        href={MCP_DOCS_HREF}
        className="group inline-flex items-center gap-2 text-[14px] text-foreground transition-colors hover:text-[var(--brand-cta)]"
        {...analyticsAttrs('home-mcp-connect')}
      >
        <McpIcon className="size-4" />
        {t('Connect your agent to Appwrite MCP')}
        <ArrowRight
          className="size-3.5 transition-transform duration-200 group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5"
          aria-hidden
        />
      </MarketingSiteLink>
    </div>
  )
}

function DeferredAiWorkspace() {
  const containerRef = useRef<HTMLDivElement>(null)
  const { hasBeenVisible } = useIntersectionVisible(containerRef, {
    rootMargin: '400px 0px',
    once: true,
  })

  return (
    <div ref={containerRef} className="min-h-[32rem]">
      {hasBeenVisible ? (
        <Suspense fallback={<div className="h-[32rem]" aria-hidden />}>
          <LazyAiAgentWorkspace />
        </Suspense>
      ) : (
        <div className="h-[32rem]" aria-hidden />
      )}
    </div>
  )
}

export function AiSection() {
  const t = useT()

  return (
    <section className="relative isolate overflow-hidden border-t border-border bg-background py-16 sm:py-20">
      <div
        className="pointer-events-none absolute inset-0 bg-[radial-gradient(circle,var(--border)_1px,transparent_1px)] bg-[length:18px_18px] opacity-70"
        aria-hidden
      />
      <AiChatSoftLight />

      <div className="relative mx-auto w-full max-w-7xl px-4 sm:px-6">
        <div className="mx-auto max-w-3xl space-y-3 text-center">
          <h2 className="font-aeonik-pro text-balance text-[36px] font-normal leading-none tracking-tight text-foreground sm:text-[44px]">
            {t('Designed for the AI agents in your workflow')}
            <span aria-hidden="true" className="heading-cursor" />
          </h2>
          <p className="mx-auto max-w-2xl text-[15px] leading-6 text-muted-foreground">
            {t(
              'Query Postgres, chart traffic, and ship a campaign. Your agent does it on a live Appwrite project.', // pragma: allowlist secret
            )}
          </p>
          <McpCta />
        </div>

        <div className="mt-10 lg:mt-12">
          <DeferredAiWorkspace />
        </div>

        <AiPluginsSection />
      </div>
    </section>
  )
}
