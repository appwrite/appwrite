import { useState, type ReactNode } from 'react'
import type {
  LaunchEventDay,
  LaunchEventDayFilm,
  LaunchEventDayAnnouncement,
  LaunchEventDayResource,
  LaunchEventDayVisual,
  LaunchEventScheduleItem,
  InitDisplayEvent,
} from '@/lib/init/types'
import type { ProductIcon } from '@/lib/products/types'
import {
  formatLaunchEventDayName,
  isFilmPlayerRevealed,
} from '@/lib/init/types'
import { useInitPresenceActivity } from '@/lib/init/init-presence-context'
import { buildInitDayPreviewActivity } from '@/lib/init/init-presence-day-activity'
import { getInitDayCardId } from '@/lib/init/scroll-to-day-card'
import { InitDayMockVisual } from './InitDayMockVisual'
import { Badge } from '@/components/ui/badge'
import { InitDayCardHeaderNav } from './InitDayCardHeaderNav'
import { InitScheduleRow } from './InitScheduleRow'
import { ArrowUpRight, BookOpen, FileText, Package, Play } from 'lucide-react'
import { useQueryClient } from '@tanstack/react-query'
import { InitFilmDialog, prefetchInitFilms } from './init5/InitFilmDialog'
import { BlogPageAnchor } from '@/components/global/shared/BlogPageAnchor'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { useT } from '@/lib/i18n/translate'
import { useInitHref } from '@/lib/init/use-init-href'
import { parseBlogPagePath, parseDocsPagePath } from '@/lib/marketing/urls'
import { cn } from '@/lib/utils'

const CARD_SHELL = 'rounded-xl border border-border bg-card/50 overflow-hidden'

/** Every link in a day card opens in a new tab, so the Init page stays open. */
const NEW_TAB = { target: '_blank', rel: 'noopener noreferrer' } as const

function VideoThumbnail({
  label,
  href,
  className,
}: {
  label: string
  href?: string
  className?: string
}) {
  const t = useT()
  const resolved = useInitHref(href)
  const inner = (
    <>
      <div
        className={cn(
          'relative flex aspect-video items-center justify-center overflow-hidden rounded-lg border border-border bg-muted/40',
          className,
        )}
      >
        <div className="absolute inset-0 bg-[radial-gradient(circle_at_30%_20%,color-mix(in_srgb,var(--brand-cta)_12%,transparent),transparent_55%)]" />
        <span className="relative flex size-9 items-center justify-center rounded-full bg-background/80 text-foreground shadow-sm backdrop-blur-sm">
          <Play className="ms-0.5 size-4 fill-current" aria-hidden />
        </span>
      </div>
      <p className="mt-2 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
        {t(label)}
      </p>
    </>
  )

  if (resolved) {
    return (
      <a
        href={resolved.href}
        {...NEW_TAB}
        className="group block transition-opacity hover:opacity-90"
      >
        {inner}
      </a>
    )
  }

  return <div>{inner}</div>
}

function DayVisual({
  visual,
  icon: Icon,
}: {
  visual?: LaunchEventDayVisual
  icon: ProductIcon
}) {
  if (visual) {
    return (
      <InitDayMockVisual
        mockVisualId={visual.mockVisualId}
        label={visual.imageAlt}
      />
    )
  }

  return (
    <div
      aria-hidden
      className="relative flex min-h-[200px] flex-1 items-center justify-center overflow-hidden rounded-lg border border-border bg-muted/30 lg:min-h-[240px]"
    >
      <div className="absolute inset-0 bg-[radial-gradient(circle_at_50%_50%,color-mix(in_srgb,var(--brand-cta)_10%,transparent),transparent_65%)]" />
      <div className="absolute inset-0 opacity-30 [background-image:radial-gradient(circle,color-mix(in_srgb,var(--border)_80%,transparent)_1px,transparent_1px)] [background-size:16px_16px]" />
      <div className="relative flex size-24 items-center justify-center rounded-full border border-[color-mix(in_srgb,var(--brand-cta)_25%,var(--border))] bg-background/60 shadow-sm backdrop-blur-sm">
        <Icon className="size-10 text-muted-foreground" />
      </div>
      <div className="absolute end-[18%] top-[28%] size-3 rounded-full bg-[var(--brand-cta)] shadow-[0_0_12px_color-mix(in_srgb,var(--brand-cta)_60%,transparent)]" />
    </div>
  )
}

const TITLE_CLASS = 'font-aeonik-pro font-normal leading-none tracking-tight'

function DayTitle({
  title,
  compact = false,
}: {
  title: string
  /** Half-width columns, when a day shows its announcements side by side. */
  compact?: boolean
}) {
  const t = useT()
  // "Introducing" gets its own line, with the product name below it.
  const introducing = title.startsWith('Introducing ')
  const name = t(introducing ? title.slice('Introducing '.length) : title)
  const lastSpace = name.lastIndexOf(' ')
  const leading = lastSpace === -1 ? '' : name.slice(0, lastSpace + 1)
  const lastWord = lastSpace === -1 ? name : name.slice(lastSpace + 1)

  return (
    <h3
      className={cn(
        TITLE_CLASS,
        compact
          ? 'text-[clamp(28px,3.2vw,34px)]'
          : 'text-[clamp(32px,4.5vw,42px)]',
        'text-balance text-foreground',
      )}
    >
      {introducing ? <span className="block">{t('Introducing')}</span> : null}
      {leading ? <span>{leading}</span> : null}
      <span className="whitespace-nowrap">
        {lastWord}
        <span aria-hidden="true" className="heading-cursor" />
      </span>
    </h3>
  )
}

/** Links title / cover / description to a day resource (usually the lead blog post). */
function DayPrimaryLink({
  href,
  className,
  children,
}: {
  href: string
  className?: string
  children: ReactNode
}) {
  const isBlogLink = Boolean(parseBlogPagePath(href))
  const isDocsLink = Boolean(parseDocsPagePath(href))
  const resolved = useInitHref(href)

  if (!resolved) {
    return <div className={className}>{children}</div>
  }

  if (isBlogLink) {
    return (
      <BlogPageAnchor href={href} className={className} {...NEW_TAB}>
        {children}
      </BlogPageAnchor>
    )
  }

  if (isDocsLink) {
    return (
      <DocsRouteLink href={href} className={className} {...NEW_TAB}>
        {children}
      </DocsRouteLink>
    )
  }

  return (
    <a href={resolved.href} {...NEW_TAB} className={className}>
      {children}
    </a>
  )
}

/**
 * The day's cover as a play button: the launch film opens in the Appwrite
 * player. Pointing at the cover warms the player and the film's playlist.
 */
function DayFilmCover({
  title,
  films,
  poweredBy,
  children,
}: {
  title: string
  films: LaunchEventDayFilm[]
  poweredBy: boolean
  children: ReactNode
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const queryClient = useQueryClient()
  const prefetch = () => prefetchInitFilms(queryClient, films)

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        onPointerEnter={prefetch}
        onFocus={prefetch}
        className="group/film relative block w-full cursor-pointer rounded-lg text-start focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
        aria-label={t('Play the {name} launch film').replace(
          '{name}',
          films.map((entry) => entry.label).join(` ${t('and')} `),
        )}
      >
        {children}
        {/* A dimmed cover and a large play button say this cover is a film. */}
        <span
          aria-hidden
          className="pointer-events-none absolute inset-0 rounded-lg bg-black/25 transition-colors duration-300 group-hover/film:bg-black/40"
        />
        <span
          aria-hidden
          className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-3"
        >
          <span className="relative flex size-16 items-center justify-center rounded-full bg-[var(--brand-cta)] text-white shadow-[0_0_0_8px_color-mix(in_srgb,var(--brand-cta)_22%,transparent),0_12px_40px_-8px_var(--brand-cta)] transition-transform duration-300 group-hover/film:scale-110 sm:size-[72px]">
            <span className="absolute inset-0 animate-ping rounded-full bg-[var(--brand-cta)] opacity-25 [animation-duration:2.4s] motion-reduce:hidden" />
            <Play className="relative ms-1 size-7 fill-current" />
          </span>
          <span className="rounded-full bg-black/70 px-3 py-1 text-[12px] font-medium text-white backdrop-blur-sm">
            {films.length > 1 ? t('Watch the launch films') : t('Watch the launch')}
          </span>
        </span>
      </button>
      <InitFilmDialog
        title={title}
        films={films}
        poweredBy={poweredBy}
        open={open}
        onOpenChange={setOpen}
      />
    </>
  )
}

/**
 * One launch in a day card: its copy (linking to its blog post) beside its
 * cover, which plays its launch film or opens the post.
 */
function DayLaunchSection({
  title,
  longDescription,
  visual,
  icon,
  films,
  articleHref,
  poweredBy,
}: {
  title: string
  longDescription: string
  visual?: LaunchEventDayVisual
  icon: ProductIcon
  films?: LaunchEventDayFilm[]
  articleHref?: string
  poweredBy: boolean
}) {
  const t = useT()
  const copyBlock = (
    <div>
      <DayTitle title={title} />
      <p className="mt-4 text-[13px] leading-relaxed text-muted-foreground transition-colors group-hover:text-foreground/80">
        {t(longDescription)}
      </p>
    </div>
  )
  const visualBlock = <DayVisual visual={visual} icon={icon} />

  return (
    <div className="grid lg:grid-cols-2">
      <div className="space-y-5 border-b border-border px-6 py-6 lg:border-b-0 lg:border-e">
        {articleHref ? (
          <DayPrimaryLink
            href={articleHref}
            className="group block transition-opacity hover:opacity-90"
          >
            {copyBlock}
          </DayPrimaryLink>
        ) : (
          copyBlock
        )}
      </div>

      <div className="flex items-center p-6">
        {films?.length ? (
          <DayFilmCover title={title} films={films} poweredBy={poweredBy}>
            {visualBlock}
          </DayFilmCover>
        ) : articleHref ? (
          <DayPrimaryLink
            href={articleHref}
            className="block w-full transition-opacity hover:opacity-90"
          >
            {visualBlock}
          </DayPrimaryLink>
        ) : (
          visualBlock
        )}
      </div>
    </div>
  )
}

/**
 * One of several launches on a day, as a column beside the others: its copy
 * (linking to its blog post), its cover playing its launch film, and its
 * links along the bottom, level with its neighbours'.
 */
function DayAnnouncementColumn({
  announcement,
  icon,
  poweredBy,
}: {
  announcement: LaunchEventDayAnnouncement
  icon: ProductIcon
  poweredBy: boolean
}) {
  const t = useT()
  const articleHref = announcement.resources.find(isBlogResource)?.href
  const copyBlock = (
    <div>
      <DayTitle title={announcement.title} compact />
      <p className="mt-4 text-[13px] leading-relaxed text-muted-foreground transition-colors group-hover:text-foreground/80">
        {t(announcement.longDescription)}
      </p>
    </div>
  )
  const visualBlock = <DayVisual visual={announcement.visual} icon={icon} />

  return (
    <section aria-label={t(announcement.title)} className="flex flex-col">
      <div className="flex flex-1 flex-col gap-6 px-6 py-6">
        {articleHref ? (
          <DayPrimaryLink
            href={articleHref}
            className="group block transition-opacity hover:opacity-90"
          >
            {copyBlock}
          </DayPrimaryLink>
        ) : (
          copyBlock
        )}
        <div className="mt-auto">
          {announcement.films?.length ? (
            <DayFilmCover
              title={announcement.title}
              films={announcement.films}
              poweredBy={poweredBy}
            >
              {visualBlock}
            </DayFilmCover>
          ) : articleHref ? (
            <DayPrimaryLink
              href={articleHref}
              className="block w-full transition-opacity hover:opacity-90"
            >
              {visualBlock}
            </DayPrimaryLink>
          ) : (
            visualBlock
          )}
        </div>
      </div>
      {announcement.resources.length > 0 ? (
        <ul className="divide-y divide-border border-t border-border">
          {announcement.resources.map((resource) => (
            <DayResourceRow key={resource.id} resource={resource} stacked />
          ))}
        </ul>
      ) : null}
    </section>
  )
}

function isBlogResource(resource: LaunchEventDayResource) {
  return resource.typeLabel.toLowerCase() === 'blog'
}

interface DayDetailCardProps {
  event: InitDisplayEvent
  day: LaunchEventDay
  scheduleItems: LaunchEventScheduleItem[]
  currentDay: number
  isRecapMode?: boolean
}

function DayResourceRow({
  resource,
  stacked = false,
}: {
  resource: LaunchEventDayResource
  /**
   * Half-width columns: one line with the label as its icon, the title, and
   * an arrow for the link, so the title never wraps in a narrow slot.
   */
  stacked?: boolean
}) {
  const t = useT()
  const type = resource.typeLabel.toLowerCase()
  const ResourceIcon =
    type === 'docs' ? BookOpen : type === 'product' ? Package : FileText
  const isBlogLink = Boolean(parseBlogPagePath(resource.href))
  const isDocsLink = Boolean(parseDocsPagePath(resource.href))
  const resolved = useInitHref(resource.href)
  // Phones give the title its own full-width line and drop the badge + action
  // below it; three inline columns left the title ~80px and shredded it.
  const rowClassName = stacked
    ? 'group flex items-center gap-3 px-6 py-3.5 transition-colors hover:bg-accent/30'
    : 'group flex flex-wrap items-center gap-x-4 gap-y-2 px-6 py-3.5 transition-colors hover:bg-accent/30 sm:flex-nowrap'
  const rowContent = stacked ? (
    // One line: the label as its icon, the title, and the link as an arrow.
    <>
      <span
        className="flex size-7 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground"
        title={t(resource.typeLabel)}
      >
        <ResourceIcon className="size-3.5" aria-hidden />
        <span className="sr-only">{t(resource.typeLabel)}</span>
      </span>
      <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-foreground">
        {resource.title}
      </span>
      <span
        className="shrink-0 text-muted-foreground transition-colors group-hover:text-foreground"
        title={t(resource.actionLabel)}
      >
        <ArrowUpRight className="size-4" aria-hidden />
        <span className="sr-only">{t(resource.actionLabel)}</span>
      </span>
    </>
  ) : (
    <>
      <span className="order-2 flex shrink-0 sm:order-none sm:w-[92px]">
        <Badge
          variant="secondary"
          className="gap-1.5 rounded-md bg-muted px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground"
        >
          <ResourceIcon className="size-3 text-muted-foreground" aria-hidden />
          {t(resource.typeLabel)}
        </Badge>
      </span>
      <span className="order-1 w-full min-w-0 flex-none text-[13px] font-medium text-foreground sm:order-none sm:w-auto sm:flex-1">
        {resource.title}
      </span>
      <span className="order-3 ms-auto flex shrink-0 items-center gap-1 text-[12px] text-muted-foreground transition-colors group-hover:text-foreground sm:order-none sm:ms-0">
        {t(resource.actionLabel)}
        <ArrowUpRight className="size-3.5" aria-hidden />
      </span>
    </>
  )

  if (!resolved) {
    return (
      <li>
        <div className={rowClassName}>{rowContent}</div>
      </li>
    )
  }

  return (
    <li>
      {isBlogLink ? (
        <BlogPageAnchor
          href={resource.href}
          className={rowClassName}
          {...NEW_TAB}
        >
          {rowContent}
        </BlogPageAnchor>
      ) : isDocsLink ? (
        <DocsRouteLink
          href={resource.href}
          className={rowClassName}
          {...NEW_TAB}
        >
          {rowContent}
        </DocsRouteLink>
      ) : (
        <a href={resolved.href} {...NEW_TAB} className={rowClassName}>
          {rowContent}
        </a>
      )}
    </li>
  )
}

export function DayDetailCard({
  event,
  day,
  scheduleItems,
  currentDay,
  isRecapMode = false,
}: DayDetailCardProps) {
  const t = useT()
  const { setTransientActivity } = useInitPresenceActivity()
  const poweredBy = isFilmPlayerRevealed(event)
  const announcements = day.announcements ?? []
  const blogResources = day.resources.filter(isBlogResource)
  const otherResources = day.resources.filter(
    (resource) => !isBlogResource(resource),
  )
  const hasListContent =
    blogResources.length > 0 ||
    scheduleItems.length > 0 ||
    otherResources.length > 0
  const footerVideos = day.footerVideos ?? []

  return (
    <article
      id={getInitDayCardId(day.day)}
      className={cn(CARD_SHELL, 'scroll-mt-28')}
      onMouseEnter={() =>
        setTransientActivity(buildInitDayPreviewActivity(day, currentDay))
      }
      onMouseLeave={() => setTransientActivity(null)}
    >
      <header className="grid grid-cols-[1fr_auto_1fr] items-center border-b border-border px-6 py-3">
        <span aria-hidden />
        <p className="text-center text-[10px] font-semibold uppercase tracking-[0.2em] text-muted-foreground">
          {t(formatLaunchEventDayName(day))} / {t(day.weekdayLabel)}
        </p>
        <div className="flex items-center justify-end gap-2">
          {!isRecapMode && day.isLive ? (
            <Badge variant="error" className="text-[10px] shrink-0">
              {t('Live')}
            </Badge>
          ) : null}
          <InitDayCardHeaderNav day={day} />
        </div>
      </header>

      {announcements.length > 0 ? (
        // A day with several launches shows them side by side.
        <div className="grid divide-y divide-border lg:grid-cols-2 lg:divide-x lg:divide-y-0">
          {announcements.map((announcement) => (
            <DayAnnouncementColumn
              key={announcement.id}
              announcement={announcement}
              icon={day.icon}
              poweredBy={poweredBy}
            />
          ))}
        </div>
      ) : (
        <DayLaunchSection
          title={day.title}
          longDescription={day.longDescription}
          visual={day.visual}
          icon={day.icon}
          films={day.films}
          articleHref={blogResources[0]?.href}
          poweredBy={poweredBy}
        />
      )}

      {hasListContent ? (
        <ul className="divide-y divide-border border-t border-border">
          {blogResources.map((resource) => (
            <DayResourceRow key={resource.id} resource={resource} />
          ))}
          {scheduleItems.map((item) => (
            <InitScheduleRow
              key={item.id}
              event={event}
              item={item}
              isRecapMode={isRecapMode}
              inlineWhenWide
              newTab
            />
          ))}
          {otherResources.map((resource) => (
            <DayResourceRow key={resource.id} resource={resource} />
          ))}
        </ul>
      ) : null}

      {footerVideos.length > 0 ? (
        <div className="grid gap-6 border-t border-border px-6 py-6 sm:grid-cols-2">
          {footerVideos.map((video) => (
            <VideoThumbnail
              key={video.id}
              label={video.label}
              href={video.href}
            />
          ))}
        </div>
      ) : null}
    </article>
  )
}
