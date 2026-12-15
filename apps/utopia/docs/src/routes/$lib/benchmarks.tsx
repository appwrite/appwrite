import { Link, createFileRoute, notFound } from '@tanstack/react-router'
import { Figure, Footnote, Legend, Multiplier, Plate, Recorded, Results, Spread, advantage } from '@/components/Bench'
import { ContentColumn, DocAsideRow, PageHeader, Section } from '@/components/Page'
import { bytes, loadLibrary, times } from '@/lib/docs'
import { share } from '@/lib/share'

export const Route = createFileRoute('/$lib/benchmarks')({
  loader: async ({ params }) => {
    const lib = await loadLibrary(params.lib)
    if (!lib?.bench?.results.length || !lib.library.bench) throw notFound()
    return { library: lib.library, bench: lib.bench, summary: lib.library.bench }
  },
  head: ({ loaderData, params }) => {
    const l = loaderData?.library
    const s = loaderData?.summary
    const title = `${l?.title ?? 'Library'} benchmarks`
    const description = s ? `${l?.title}: ${advantage(s.speedup)} than PHP, the geometric mean of ${s.benchmarks} recorded benchmarks.` : 'Rust against PHP.'
    return { meta: share({ title, description, image: `/og/${params.lib}.png`, alt: description }) }
  },
  component: BenchmarksPage,
  notFoundComponent: () => <div className="text-muted-foreground">This library has no recorded benchmarks against PHP.</div>,
})

/** A library's recorded benchmarks against its PHP package: the run in four figures and its spread, then every benchmark. */
function BenchmarksPage() {
  const { library: l, bench, summary: s } = Route.useLoaderData()
  const speedups = bench.results.filter((r) => !r.compat).map((r) => r.php.ns / r.rust.ns)
  const rss = (side: 'php' | 'rust') => Math.max(0, ...bench.results.map((r) => r[side].rss ?? 0))
  return (
    <DocAsideRow reserveAside>
      <ContentColumn>
        <PageHeader
          eyebrow={
            <Link to="/$lib" params={{ lib: l.slug }} className="hover:text-foreground">
              {l.title}
            </Link>
          }
          title="Benchmarks"
        >
          The same work timed in PHP and in Rust, each in its own process on one machine. The multiplier is PHP’s time over Rust’s: above 1×, Rust is faster.
        </PageHeader>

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

        <Section id="results" title="Every benchmark" description="Lower time is better. Hover a bar for its fastest and slowest sample.">
          <Results bench={bench} />
          <Footnote bench={bench} />
        </Section>
      </ContentColumn>
    </DocAsideRow>
  )
}
