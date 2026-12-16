import { Link, createFileRoute, notFound } from '@tanstack/react-router'
import { Figure, Footnote, Legend, Multiplier, Plate, Recorded, Results, Spread, advantage } from '@/components/Bench'
import { ExampleView } from '@/components/Code'
import { Markdown } from '@/components/Markdown'
import { PageHeader, Section, WithToc } from '@/components/Page'
import { SizeLine } from '@/components/Size'
import { StatusBadge } from '@/components/Status'
import { STATUS, bytes, formatCount, loadLibrary, times, type Bench, type BenchSummary, type LibrarySummary } from '@/lib/docs'
import { share } from '@/lib/share'

export const Route = createFileRoute('/vs-php/$lib')({
  loader: async ({ params }) => {
    const lib = await loadLibrary(params.lib)
    if (!lib?.library.php) throw notFound()
    // The examples of its docs that give the PHP call too: the guide's, then the crate root's.
    const pairs = [...lib.guide.flatMap((b) => ('example' in b ? [b.example] : [])), ...lib.examples].filter((e) => e.rust && e.php)
    return { library: lib.library, classes: lib.classes, bench: lib.bench, notes: lib.php_notes ?? '', pairs }
  },
  head: ({ loaderData, params }) => {
    const l = loaderData?.library
    const s = l?.bench
    const title = `${l?.title ?? 'Library'} vs PHP`
    const description = s ? `${l?.title}: ${advantage(s.speedup)} than PHP, the geometric mean of ${s.benchmarks} recorded benchmarks.` : `${l?.title ?? 'A library'} in Rust and in PHP.`
    return { meta: share({ title, description, image: `/og/${params.lib}.png`, alt: description }) }
  },
  component: LibraryVsPhp,
  notFoundComponent: () => <div className="text-muted-foreground">No PHP library by that name.</div>,
})

/** What Appwrite runs of this library today: the classes the extension serves from Rust, and what is still PHP. */
function Migration({ l, classes }: { l: LibrarySummary; classes: { rust: string[]; php: string[] } }) {
  const list = (title: string, names: string[]) =>
    names.length ? (
      <details>
        <summary className="cursor-pointer text-[11px] tracking-wider text-muted-foreground uppercase select-none hover:text-foreground">
          {title} ({names.length})
        </summary>
        <div className="mt-2 flex flex-wrap gap-1.5">
          {names.map((n) => (
            <code key={n} className="rounded border border-border px-1.5 py-0.5 font-mono text-[11.5px] [overflow-wrap:anywhere]">
              {n}
            </code>
          ))}
        </div>
      </details>
    ) : null
  return (
    <Section id="migration" title="In Appwrite" description={STATUS[l.status].note}>
      <div className="grid gap-4 rounded-lg border border-border bg-card p-4 text-[13px]">
        <div className="flex flex-wrap items-baseline gap-x-6 gap-y-2">
          {l.classes.rust ? (
            <span>
              <b className="font-display text-[20px] font-medium tabular-nums">{formatCount(l.classes.rust)}</b> PHP classes served from Rust
            </span>
          ) : null}
          {l.classes.php ? (
            <span>
              <b className="font-display text-[20px] font-medium tabular-nums">{formatCount(l.classes.php)}</b> still PHP
            </span>
          ) : null}
          <SizeLine lib={l} />
        </div>
        {list('Served from Rust', classes.rust)}
        {list('Still PHP', classes.php)}
      </div>
    </Section>
  )
}

/** Its recorded benchmarks against its PHP package: the run in four figures and its spread, then every benchmark. */
function Performance({ bench, summary: s }: { bench: Bench; summary: BenchSummary }) {
  const speedups = bench.results.filter((r) => !r.compat).map((r) => r.php.ns / r.rust.ns)
  const rss = (side: 'php' | 'rust') => Math.max(0, ...bench.results.map((r) => r[side].rss ?? 0))
  return (
    <>
      <Section id="performance" title="Performance" description="The same work timed in PHP and in Rust, each in its own process on one machine. The multiplier is PHP’s time over Rust’s: above 1×, Rust is faster.">
        <div className="grid gap-3">
          <div>
            <Plate>
              <Figure label="Time per call" note={`Geometric mean of ${s.benchmarks} benchmark${s.benchmarks === 1 ? '' : 's'}`}>
                <Multiplier x={s.speedup} />
                <span className="text-[15px] text-muted-foreground">{s.speedup >= 1 ? 'faster' : 'slower'}</span>
              </Figure>
              <Figure label="CPU per call" note={s.cpu ? 'Process CPU time, geometric mean' : 'Not measured in this run'}>
                {s.cpu ? (
                  <>
                    <Multiplier x={s.cpu} />
                    <span className="text-[15px] text-muted-foreground">less</span>
                  </>
                ) : (
                  <span className="title text-muted-foreground">—</span>
                )}
              </Figure>
              <Figure label="Memory" note={s.memory ? `Peak resident: PHP ${bytes(rss('php'))}, Rust ${bytes(rss('rust'))}` : 'Not measured in this run'}>
                {s.memory ? (
                  <>
                    <Multiplier x={s.memory} />
                    <span className="text-[15px] text-muted-foreground">less</span>
                  </>
                ) : (
                  <span className="title text-muted-foreground">—</span>
                )}
              </Figure>
              <Figure label="Rust wins" note={`From ${times(s.range[0])} to ${times(s.range[1])}`}>
                <span className="title tabular-nums">
                  {s.faster}
                  <span className="text-[0.55em] text-muted-foreground"> / {s.benchmarks}</span>
                </span>
              </Figure>
            </Plate>
            <div className="border border-t-0 border-border bg-card px-5 pt-4 pb-3">
              <Spread values={speedups} mean={s.speedup} />
            </div>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
            <Recorded bench={bench} />
            <Legend />
          </div>
        </div>
      </Section>
      <Section id="results" title="Every benchmark" description="Lower time is better. Hover a bar for its fastest and slowest sample.">
        <Results bench={bench} />
        <Footnote bench={bench} />
      </Section>
    </>
  )
}

/** A library in Rust and in PHP: how far it has moved, how much faster its crate runs, and its examples in both. */
function LibraryVsPhp() {
  const { library: l, classes, bench, notes, pairs } = Route.useLoaderData()
  const migration = !!(l.classes.rust || l.classes.php)
  const measured = bench?.results.length && l.bench ? { bench, summary: l.bench } : null
  const toc = [
    ...(migration ? [{ id: 'migration', label: 'In Appwrite' }] : []),
    ...(measured ? [{ id: 'performance', label: 'Performance' }, { id: 'results', label: 'Every benchmark' }] : []),
    ...(notes ? [{ id: 'from-php', label: 'From PHP' }] : []),
    ...(pairs.length ? [{ id: 'api', label: 'Side by side' }] : []),
  ]
  return (
    <WithToc toc={toc}>
      <PageHeader
        eyebrow={
          <Link to="/vs-php" className="hover:text-foreground">
            Rust vs PHP
          </Link>
        }
        title={l.title}
        aside={<StatusBadge status={l.status} />}
      >
        <span className="font-mono text-[14px]">{l.php?.package}</span>
        {l.rust ? (
          <>
            {' '}
            moves to{' '}
            <Link to="/$lib" params={{ lib: l.slug }} className="font-mono text-[14px] text-foreground underline decoration-ring underline-offset-4 hover:text-highlight hover:decoration-highlight">
              {l.rust.name}
            </Link>
            .
          </>
        ) : null}{' '}
        {l.bench ? `It runs ${advantage(l.bench.speedup)} than PHP across ${l.bench.benchmarks} benchmarks.` : null}
      </PageHeader>

      {migration ? <Migration l={l} classes={classes} /> : null}

      {measured ? <Performance bench={measured.bench} summary={measured.summary} /> : null}

      {notes ? (
        <Section id="from-php" title="From PHP" description="What the crate's docs say about the PHP library it replaces: which Rust item stands for each PHP class and method, and where the two differ.">
          <Markdown text={notes} />
        </Section>
      ) : null}

      {pairs.length ? (
        <Section id="api" title="Side by side" description="The examples of its docs, in Rust and as the PHP call Appwrite makes, which the extension answers from the crate.">
          <div className="grid gap-4">
            {pairs.map((e, i) => (
              <ExampleView key={i} example={e} php />
            ))}
          </div>
        </Section>
      ) : null}
    </WithToc>
  )
}
