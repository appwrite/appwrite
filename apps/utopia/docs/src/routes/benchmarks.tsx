import { Link, createFileRoute, getRouteApi } from '@tanstack/react-router'
import { ArrowUpRight } from 'lucide-react'
import { Figure, Multiplier, Plate, Range, Spread, advantage, rangeScale, tick } from '@/components/Bench'
import { PageHeader, Section } from '@/components/Page'
import { times, type LibrarySummary } from '@/lib/docs'
import { share } from '@/lib/share'
import { day } from '@/lib/time'

const root = getRouteApi('__root__')

export const Route = createFileRoute('/benchmarks')({
  head: () => ({
    meta: share({
      title: 'Benchmarks',
      description: 'Every Utopia crate timed against the PHP library it replaces: the same work, in-process, on one machine.',
    }),
  }),
  component: Benchmarks,
})

/** Every library's recorded run against PHP, fastest first, on one log scale: the spread behind the home page's figure. */
function Benchmarks() {
  const index = root.useLoaderData()
  const all = index?.bench
  const libs = (index?.libraries ?? []).filter((l): l is LibrarySummary & { bench: NonNullable<LibrarySummary['bench']> } => !!l.bench).sort((a, b) => b.bench.speedup - a.bench.speedup)
  // Past 100×, a range runs off the scale: one outlier would otherwise squeeze every other library to the left.
  const CAP = 100
  const { at, ticks } = rangeScale(libs.flatMap((l) => l.bench.range), CAP)
  if (!index || !all) return null
  const dates = libs.map((l) => l.bench.date).sort()
  return (
    <div className="mx-auto grid w-full max-w-[1100px] gap-10">
      <PageHeader eyebrow="Rust and PHP" title="Benchmarks">
        Each crate is timed against the PHP library it replaces: the same work, each in its own process on one machine, recorded with{' '}
        <code className="font-mono text-[14px]">bin/compat bench</code>. The multiplier is PHP’s time over Rust’s.
      </PageHeader>

      <div>
        <Plate>
          <Figure label="Faster than PHP" note={`Geometric mean of ${all.benchmarks} benchmarks in ${all.libraries} libraries`}>
            <Multiplier x={all.speedup} />
          </Figure>
          <Figure label="Rust wins" note={`${all.benchmarks - all.faster} at or near parity`}>
            <span className="title tabular-nums">
              {all.faster}
              <span className="text-[0.55em] text-muted-foreground"> / {all.benchmarks}</span>
            </span>
          </Figure>
          <Figure label="At peak" note={`${all.peak.title}: ${all.peak.description.charAt(0).toLowerCase()}${all.peak.description.slice(1)}`}>
            <Multiplier x={all.peak.speedup} />
          </Figure>
          <Figure label="Recorded" note="The latest run, on one machine">
            <span className="title text-[0.62em] leading-[1.6]">{dates.length ? day(dates[dates.length - 1]) : '—'}</span>
          </Figure>
        </Plate>
        <div className="border border-t-0 border-border bg-card px-5 pt-4 pb-3">
          <Spread values={all.speedups} mean={all.speedup} cap={100} />
        </div>
      </div>

      <Section id="libraries" title="By library" description="Each line runs from a library’s slowest benchmark to its fastest; the square is their geometric mean. The dashed rule is parity with PHP.">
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
                to="/$lib/benchmarks"
                params={{ lib: l.slug }}
                className="group grid items-center gap-x-6 gap-y-2 border-b border-border px-5 py-3.5 transition-colors last:border-b-0 hover:bg-accent/50 md:grid-cols-[minmax(150px,210px)_minmax(0,1fr)_5.5rem_6.5rem]"
                title={`${l.title}: ${advantage(l.bench.speedup)} than PHP; benchmarks from ${times(l.bench.range[0])} to ${times(l.bench.range[1])}`}
              >
                <span className="grid min-w-0 gap-0.5">
                  <span className="flex items-center gap-1.5 font-display text-[14.5px] font-semibold tracking-tight">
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
      </Section>
    </div>
  )
}
