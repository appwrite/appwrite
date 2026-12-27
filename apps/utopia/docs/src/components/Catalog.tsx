import { Link } from '@tanstack/react-router'
import { Search, X } from 'lucide-react'
import { LayoutToggle, LibraryList, Section } from './Page'
import { crates, type Index, type LibrarySummary } from '@/lib/docs'
import { useDebug } from '@/lib/prefs'
import { epoch } from '@/lib/time'

/**
 * The crates, as the home page ends and the Libraries page shows them: the
 * search and filters (kept in the URL), and the list by category or in the
 * chosen order.
 */

/** How the list is ordered; anything but `category` shows one list instead of a section per category. */
type Sort = 'category' | 'name' | 'released' | 'stars' | 'size' | 'lines' | 'examples'

const SORTS: { id: Sort; label: string }[] = [
  { id: 'category', label: 'Category' },
  { id: 'name', label: 'Name' },
  { id: 'released', label: 'Recently released' },
  { id: 'stars', label: 'Stars' },
  { id: 'size', label: 'Size (API items)' },
  { id: 'lines', label: 'Size (lines of Rust)' },
  { id: 'examples', label: 'Examples' },
]

export interface Filters {
  q?: string
  category?: string
  sort?: Sort
}

/** The filters from a route's search params. */
export function filtersFrom(search: Record<string, unknown>): Filters {
  return {
    q: typeof search.q === 'string' && search.q ? search.q : undefined,
    category: typeof search.category === 'string' && search.category ? search.category : undefined,
    sort: SORTS.some((o) => o.id === search.sort && o.id !== 'category') ? (search.sort as Sort) : undefined,
  }
}

/** Whether a crate matches the search text: its name, crate name, description or category. */
function matches(l: LibrarySummary, term: string, category: string) {
  if (!term) return true
  return [l.title, l.slug, l.description, l.rust?.crate, category].join(' ').toLowerCase().includes(term)
}

/** Libraries in the chosen order: largest or furthest along first; name breaks ties. */
function sorted(libs: LibrarySummary[], sort: Sort): LibrarySummary[] {
  const by = (key: (l: LibrarySummary) => number) => (a: LibrarySummary, b: LibrarySummary) => key(b) - key(a) || a.title.localeCompare(b.title)
  const order = {
    category: by(() => 0),
    name: (a: LibrarySummary, b: LibrarySummary) => a.title.localeCompare(b.title),
    released: by((l) => epoch(l.released)),
    stars: by((l) => l.rust?.stars ?? -1),
    size: by((l) => l.counts.items),
    lines: by((l) => l.size.rust?.total ?? -1),
    examples: by((l) => l.counts.examples),
  }[sort]
  return [...libs].sort(order)
}

export function Catalog({ index, filters, set }: { index: Index; filters: Filters; set: (patch: Filters) => void }) {
  const all = crates(index.libraries, useDebug())
  const bySlug = new Map(all.map((l) => [l.slug, l]))
  const term = (filters.q ?? '').trim().toLowerCase()
  const categoryTitle = new Map(index.categories.map((c) => [c.id, c.title]))
  // The category counts honour the search, so a choice never leads to an empty page unawares.
  const visible = (l: LibrarySummary, ignore?: 'category') =>
    matches(l, term, categoryTitle.get(l.category) ?? '') && (ignore === 'category' || !filters.category || l.category === filters.category)
  const shown = all.filter((l) => visible(l))
  const total = all.length
  const filtered = !!(term || filters.category)
  const categories = index.categories.filter((c) => !filters.category || c.id === filters.category)
  const sort: Sort = filters.sort ?? 'category'
  return (
    <>
      <div id="libraries" className="trace-rule trace-bottom sticky top-14 z-10 -mx-2 grid scroll-mt-14 gap-3 border-b border-foreground bg-background px-2 pt-3 pb-3">
        <div className="flex flex-wrap items-center gap-2">
          <label className="flex h-9 min-w-0 flex-[1_1_280px] items-center gap-2 border border-border bg-card px-3 text-muted-foreground transition-colors focus-within:border-foreground">
            <Search className="size-4 flex-none" />
            <input
              type="search"
              value={filters.q ?? ''}
              onChange={(e) => set({ q: e.target.value || undefined })}
              placeholder="Search libraries and crates"
              aria-label="Search libraries"
              className="min-w-0 flex-1 bg-transparent text-[13.5px] text-foreground outline-none placeholder:text-muted-foreground"
            />
          </label>
          <select
            value={filters.category ?? ''}
            onChange={(e) => set({ category: e.target.value || undefined })}
            aria-label="Category"
            className="h-9 border border-border bg-card pr-8 pl-2.5 text-[13px] text-foreground"
          >
            <option value="">All categories</option>
            {index.categories.map((c) => (
              <option key={c.id} value={c.id}>
                {c.title} ({all.filter((l) => l.category === c.id && visible(l, 'category')).length})
              </option>
            ))}
          </select>
          <select
            value={sort}
            onChange={(e) => set({ sort: e.target.value === 'category' ? undefined : (e.target.value as Sort) })}
            aria-label="Sort by"
            title="Sort by"
            className="h-9 border border-border bg-card pr-8 pl-2.5 text-[13px] text-foreground"
          >
            {SORTS.map((o) => (
              <option key={o.id} value={o.id}>
                Sort: {o.label}
              </option>
            ))}
          </select>
          <LayoutToggle />
          {filtered ? (
            <button
              type="button"
              onClick={() => set({ q: undefined, category: undefined })}
              className="inline-flex h-9 items-center gap-1.5 rounded-md px-2.5 text-[13px] text-muted-foreground hover:bg-accent hover:text-foreground"
            >
              <X className="size-3.5" />
              Clear
            </button>
          ) : null}
        </div>
        <span className="justify-self-end font-mono text-[11px] text-muted-foreground tabular-nums">
          {shown.length} of {total} libraries
        </span>
      </div>
      {shown.length ? null : (
        <div className="grid justify-items-center gap-2 rounded-lg border border-dashed border-border px-4 py-10 text-center">
          <span className="text-[15px]">No libraries match</span>
          <span className="text-[13px] text-muted-foreground">Try another search, or clear the filters.</span>
          <button type="button" onClick={() => set({ q: undefined, category: undefined })} className="mt-1 rounded-md border border-border px-3 py-1.5 text-[13px] hover:bg-accent">
            Clear filters
          </button>
        </div>
      )}
      {sort !== 'category' && shown.length ? (
        <Section title={`Sorted by ${SORTS.find((o) => o.id === sort)?.label}`}>
          <LibraryList libs={sorted(shown, sort)} />
        </Section>
      ) : null}
      {sort === 'category' && categories.map((c) => {
        const libs = c.libraries.map((s) => bySlug.get(s)).filter((l): l is LibrarySummary => !!l && visible(l))
        return libs.length ? (
        <Section key={c.id} id={c.id} title={c.title} description={c.description} number={index.categories.indexOf(c) + 1}>
          <LibraryList libs={libs} />
          <Link to="/categories/$category" params={{ category: c.id }} className="justify-self-start text-[13px] text-muted-foreground transition-colors hover:text-highlight">
            About {c.title.toLowerCase()} →
          </Link>
        </Section>
        ) : null
      })}
    </>
  )
}
