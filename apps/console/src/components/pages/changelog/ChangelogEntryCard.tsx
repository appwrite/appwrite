import { Link } from '@tanstack/react-router'
import { formatDate } from '@/lib/date-utils'
import type { ChangelogEntry } from '@/lib/changelog/types'
import { ChangelogMarkdown } from './ChangelogMarkdown'
import { TAG_LABELS } from './ChangelogFilters'

type ChangelogEntryCardProps = {
  entry: ChangelogEntry
}

export function ChangelogEntryCard({ entry }: ChangelogEntryCardProps) {
  // A tag without a label would render as an empty pill.
  const labeledTags = entry.parsedTags.filter((tag) => TAG_LABELS[tag])

  return (
    <article className="grid min-w-0 gap-5">
      <time
        className="text-[11px] font-semibold uppercase tracking-[0.2em] text-muted-foreground"
        dateTime={entry.date}
      >
        {formatDate(entry.date)}
      </time>

      {entry.cover ? (
        <Link
          to="/changelog/entry/$entry"
          params={{ entry: entry.slug }}
          className="block overflow-hidden rounded-xl border border-border bg-card/40"
        >
          <img
            src={entry.cover}
            alt=""
            loading="lazy"
            className="aspect-video w-full object-cover"
          />
        </Link>
      ) : null}

      <div className="min-w-0 overflow-x-clip px-4 sm:px-0">
        <h2 className="mb-8 font-aeonik-pro text-[22px] font-normal leading-tight text-foreground sm:text-[24px]">
          <Link
            to="/changelog/entry/$entry"
            params={{ entry: entry.slug }}
            className="transition-colors hover:text-foreground/80"
          >
            {entry.title}
          </Link>
        </h2>
        <ChangelogMarkdown content={entry.content} />
        
        {labeledTags.length > 0 && (
          <div className="mt-6 flex flex-wrap gap-2">
            {labeledTags.map((tag) => (
              <span
                key={tag}
                className="inline-flex items-center px-2.5 py-1 rounded-md text-xs font-medium bg-muted/50 text-muted-foreground border border-border/50"
              >
                {TAG_LABELS[tag]}
              </span>
            ))}
          </div>
        )}
      </div>
    </article>
  )
}
