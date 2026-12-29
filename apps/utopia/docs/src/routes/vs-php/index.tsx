import { Link, createFileRoute, getRouteApi } from '@tanstack/react-router'
import { ArrowUpRight } from 'lucide-react'
import { Figure, Multiplier, Plate, Range, Spread, advantage, rangeScale, tick } from '@/components/Bench'
import { ExampleView } from '@/components/Code'
import { Markdown } from '@/components/Markdown'
import { PageHeader, Section } from '@/components/Page'
import { StatusBadge, StatusDot } from '@/components/Status'
import { STATUS, STATUSES, formatCount, listed, loadLibrary, progressLine, times, type Index, type LibrarySummary, type Status } from '@/lib/docs'
import { useDebug } from '@/lib/prefs'
import { share } from '@/lib/share'
import { day } from '@/lib/time'
import moving from '../../../content/vs-php.md?raw'

const root = getRouteApi('__root__')

export const Route = createFileRoute('/vs-php/')({
  // The user-agent guide's first example with its PHP twin: one API in both languages.
  loader: async () => {
    const lib = await loadLibrary('user-agent')
    const example = lib?.guide.flatMap((b) => ('example' in b ? [b.example] : [])).find((e) => e.rust && e.php) ?? null
    return { example }
  },
  head: () => ({
    meta: share({
      title: 'Rust vs PHP',
      description: 'How far the Utopia libraries have moved from PHP to Rust, and how much faster each crate runs than the PHP library it replaces.',
    }),
  }),
  component: VsPhp,
})

const BAR: Record<Status, string> = { rust: 'bg-ok', partial: 'bg-progress', switchable: 'bg-started', planned: 'bg-planned/40', unplanned: '' }

/** The move in one box: libraries on Rust of all the PHP ones, as a bar by status, and the classes and lines on each side. */
function Progress({ index }: { index: Index }) {
  const debug = useDebug()
  const shown = index.libraries.filter((l) => listed(l, debug))
  const php = shown.filter((l) => l.php)
  const moving = php.filter((l) => l.status !== 'unplanned')
  const count = (s: Status) => php.filter((l) => l.status === s).length
  return (
    <div className="grid min-w-0 gap-3 border border-border bg-card p-4">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <span className="text-[13px] font-medium">From PHP to Rust</span>
        <span className="text-[13px] text-muted-foreground tabular-nums">{progressLine(shown)}</span>
      </div>
      <div className="flex h-2 overflow-hidden rounded-full bg-muted">
        {STATUSES.filter((s) => s !== 'unplanned').map((s) => (
          <span key={s} className={BAR[s]} style={{ width: `${(count(s) / (moving.length || 1)) * 100}%` }} />
        ))}
      </div>
      <p className="m-0 text-[12.5px] text-muted-foreground">
        <span className="text-foreground tabular-nums">{formatCount(index.classes.rust)}</span> PHP classes are served from Rust, in{' '}
        <span className="text-foreground tabular-nums">{formatCount(index.size.rust.total)}</span> lines of Rust ({formatCount(index.size.rust.code)} code).{' '}
        <span className="text-foreground tabular-nums">{formatCount(index.classes.php)}</span> classes and {formatCount(index.size.php.total)} lines are still PHP.
      </p>
      <div className="flex flex-wrap gap-x-5 gap-y-1">
        {STATUSES.map((s) => (
          <span key={s} className="inline-flex items-center gap-1.5 text-[12px] text-muted-foreground" title={STATUS[s].note}>
            <StatusDot status={s} />
            {STATUS[s].label} <span className="text-foreground tabular-nums">{count(s)}</span>
          </span>
        ))}
      </div>
    </div>
  )
}

/** A PHP library in the move: its package and crate, its classes on each side, its speed and status. Faded while it is still only PHP. */
function MigrationRow({ lib }: { lib: LibrarySummary }) {
  const className = 'grid items-center gap-x-6 gap-y-1.5 px-4 py-3 sm:grid-cols-[minmax(0,1fr)_auto]'
  const body = (
    <>
      <span className="grid min-w-0 gap-0.5">
        <span className={`flex items-center gap-1.5 font-display text-[14.5px] font-semibold tracking-tight ${lib.debug ? 'text-debug' : ''}`}>
          {lib.title}
          {lib.rust ? <ArrowUpRight className="size-3.5 text-transparent transition-colors group-hover:text-highlight" /> : null}
        </span>
        <span className="truncate font-mono text-[11px] text-muted-foreground">
          {lib.php?.package}
          {lib.rust ? ` → ${lib.rust.name}` : lib.replacement ? ` → ${lib.replacement}` : ''}
        </span>
      </span>
      <span className="flex flex-wrap items-center gap-x-4 gap-y-1 font-mono text-[11px] whitespace-nowrap text-muted-foreground tabular-nums sm:justify-end">
        {lib.classes.rust ? <span title="PHP classes the extension serves from the crate">{formatCount(lib.classes.rust)} on Rust</span> : null}
        {lib.classes.php ? <span title="Classes of the package still written in PHP">{formatCount(lib.classes.php)} still PHP</span> : null}
        {lib.bench ? <span className="text-ink-soft">{advantage(lib.bench.speedup)}</span> : null}
        <StatusBadge status={lib.status} />
      </span>
    </>
  )
  if (!lib.rust) return <div className={`${className} [&>*]:opacity-45`}>{body}</div>
  return (
    <Link to="/vs-php/$lib" params={{ lib: lib.slug }} className={`group ${className} transition-colors hover:bg-background`}>
      {body}
    </Link>
  )
}

/** Every PHP library, a group per status, furthest along first. */
function Migration({ index }: { index: Index }) {
  const debug = useDebug()
  const php = index.libraries.filter((l) => l.php && listed(l, debug)).sort((a, b) => a.title.localeCompare(b.title))
  return (
    <div className="grid gap-8">
      <Progress index={index} />
      {STATUSES.map((s) => {
        const list = php.filter((l) => l.status === s)
        return list.length ? (
          <div key={s} className="grid gap-3">
            <div className="grid gap-1">
              <h3 className="flex items-center gap-2 text-[17px]">
                <StatusDot status={s} />
                {STATUS[s].label}
                <span className="font-mono text-[12px] text-muted-foreground tabular-nums">{list.length}</span>
              </h3>
              <p className="m-0 text-[13px] text-muted-foreground">{STATUS[s].note}</p>
            </div>
            <div className="grid divide-y divide-border border border-border bg-card">
              {list.map((l) => (
                <MigrationRow key={l.slug} lib={l} />
              ))}
            </div>
          </div>
        ) : null
      })}
    </div>
  )
}

/** Every library's recorded run against PHP, fastest first, on one log scale. */
function Performance({ index }: { index: Index }) {
  const all = index.bench
  const debug = useDebug()
  const libs = index.libraries.filter((l): l is LibrarySummary & { bench: NonNullable<LibrarySummary['bench']> } => !!l.bench && listed(l, debug)).sort((a, b) => b.bench.speedup - a.bench.speedup)
  // Past 100×, a range runs off the scale: one outlier would otherwise squeeze every other library to the left.
  const CAP = 100
  const { at, ticks } = rangeScale(libs.flatMap((l) => l.bench.range), CAP)
  if (!all) return <p className="m-0 text-[13px] text-muted-foreground">No benchmarks recorded yet.</p>
  const dates = libs.map((l) => l.bench.date).sort()
  return (
    <div className="grid gap-8">
      <div>
        <Plate>
          <Figure label="Faster than PHP" note={`The median of ${all.libraries} crates, each against its PHP package`}>
            <Multiplier x={all.typical} />
          </Figure>
          <Figure label="Rust wins" note={`${all.benchmarks - all.faster} at or near parity`}>
            <span className="title tabular-nums">
              {all.faster}
              <span className="text-[0.55em] text-muted-foreground"> / {all.benchmarks}</span>
            </span>
          </Figure>
          <Figure label="Per benchmark" note={`Geometric mean of all ${all.benchmarks}, marked below`}>
            <Multiplier x={all.speedup} />
          </Figure>
          <Figure label="Recorded" note="Each crate’s latest run, PHP and Rust on the same machine">
            <span className="title text-[0.62em] leading-[1.6]">{dates.length ? [...new Set([day(dates[0]), day(dates[dates.length - 1])])].join(' – ') : '—'}</span>
          </Figure>
        </Plate>
        <div className="border border-t-0 border-border bg-card px-5 pt-4 pb-3">
          <Spread values={all.speedups} mean={all.speedup} cap={100} />
        </div>
      </div>

      <div className="grid gap-3">
        <div className="grid gap-1">
          <h3 className="text-[17px]">By library</h3>
          <p className="m-0 text-[13px] text-muted-foreground">Each line runs from a library’s slowest benchmark to its fastest; the square is their geometric mean. The dashed rule is parity with PHP.</p>
        </div>
        <div className="border border-border bg-card">
          <div className="hidden grid-cols-[minmax(150px,210px)_minmax(0,1fr)_5.5rem_6.5rem] items-end gap-6 border-b border-border px-5 pt-3 pb-2 md:grid">
            <span className="label text-muted-foreground">Library</span>
            <div className="relative h-4">
              {ticks.map((d) => (
                <span key={d} className="absolute bottom-0 -translate-x-1/2 font-mono text-[9.5px] text-muted-foreground" style={{ left: `${at(d)}%` }}>
                  {tick(d)}
                </span>
              ))}
            </div>
            <span className="label text-right text-muted-foreground">Mean</span>
            <span className="label text-right text-muted-foreground">Benchmarks</span>
          </div>
          {libs.map((l) => (
            <Link
              key={l.slug}
              to="/vs-php/$lib"
              params={{ lib: l.slug }}
              className="group grid items-center gap-x-6 gap-y-2 border-b border-border px-5 py-3.5 transition-colors last:border-b-0 hover:bg-accent/50 md:grid-cols-[minmax(150px,210px)_minmax(0,1fr)_5.5rem_6.5rem]"
              title={`${l.title}: ${advantage(l.bench.speedup)} than PHP; benchmarks from ${times(l.bench.range[0])} to ${times(l.bench.range[1])}`}
            >
              <span className="grid min-w-0 gap-0.5">
                <span className={`flex items-center gap-1.5 font-display text-[14.5px] font-semibold tracking-tight ${l.debug ? 'text-debug' : ''}`}>
                  {l.title}
                  <ArrowUpRight className="size-3.5 text-transparent transition-colors group-hover:text-highlight" />
                </span>
                <span className="truncate font-mono text-[11px] text-muted-foreground">{l.rust?.crate}</span>
              </span>
              <div className="relative">
                {ticks.map((d) => (
                  <span key={d} className={`pointer-events-none absolute -inset-y-3.5 w-px ${d === 1 ? 'border-l border-dashed border-ring' : 'bg-border/60'}`} style={{ left: `${at(d)}%` }} />
                ))}
                <Range range={l.bench.range} mean={l.bench.speedup} at={at} cap={CAP} />
              </div>
              <span className="text-right text-[20px] leading-none text-foreground">
                <Multiplier x={l.bench.speedup} />
              </span>
              <span className="text-right font-mono text-[11.5px] text-muted-foreground tabular-nums">
                {l.bench.faster === l.bench.benchmarks ? l.bench.benchmarks : `${l.bench.faster} of ${l.bench.benchmarks}`} faster
              </span>
            </Link>
          ))}
        </div>
        <p className="m-0 text-[12px] text-muted-foreground">
          Geometric means leave out benchmarks that time a PHP-compatibility codec no Rust hot path uses. Open a library for each of its benchmarks, with CPU and memory.
        </p>
      </div>
    </div>
  )
}

/** Everything the site says about PHP: how far the libraries have moved to Rust, how much faster the crates run, one API in both languages, and how a library moves. */
function VsPhp() {
  const index = root.useLoaderData()
  const { example } = Route.useLoaderData()
  if (!index) return null
  return (
    <div className="mx-auto grid w-full max-w-[1100px] gap-10">
      <PageHeader eyebrow="Rust and PHP" title="Rust vs PHP">
        Utopia began as a set of PHP libraries, and each is being rebuilt as a Rust crate. Appwrite loads the crates through its PHP extension, so its code keeps calling the same classes while
        Rust answers them, and the PHP source is deleted. This page tracks the move, and how much faster the crates run than the PHP they replace.
      </PageHeader>

      <Section id="migration" number={1} title="Migration" description="One library at a time. A library counts as moved once Appwrite runs any of it from its crate.">
        <Migration index={index} />
      </Section>

      <Section
        id="performance"
        number={2}
        title="Performance"
        description={
          <>
            Each crate is timed against the PHP library it replaces: the same work, each in its own process on one machine, recorded with{' '}
            <code className="font-mono text-[13px]">bin/compat bench</code>. The multiplier is PHP’s time over Rust’s.
          </>
        }
      >
        <Performance index={index} />
      </Section>

      {example ? (
        <Section id="api" number={3} title="Same API" description="Each crate keeps the shape of its PHP library, so code and knowledge move across with it. In Appwrite, the PHP call runs the Rust crate through the extension.">
          <ExampleView example={example} php />
        </Section>
      ) : null}

      <Section id="moving" number={example ? 4 : 3} title="Moving a library">
        <Markdown text={moving} />
      </Section>
    </div>
  )
}
