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
        {l.slug === 'database' && (
          <Section id="production" title="Production API latency" description="Time to serve HTTP requests on Appwrite Cloud during the December 2026 rollout.">
            <div className="space-y-5 text-sm">
              <div>
                <h3 className="font-semibold">Read one TablesDB row</h3>
                <p>On December 11, 2026, from 17:30 to 18:00 UTC, the fleet p95 was <strong>9.66 ms on Rust</strong> (about 198,810 requests)
                  and <strong>108.98 ms on PHP</strong> (about 14,309 requests). Both served the same GET route. Traffic mixes
                  differed by project and region. Sydney reported only Rust traffic for this route and Toronto only PHP.</p>
              </div>
              <div>
                <h3 className="font-semibold">List users</h3>
                <p>Across Frankfurt, New York, San Francisco, Sydney and Toronto, <code>GET /v1/users</code> had a lower p95
                  and a higher p99 on Rust. Each window ran from 11:52:13 to 12:52:13 UTC. The PHP traffic included Console requests.</p>
                <table className="mt-2 w-full text-left tabular-nums">
                  <caption className="sr-only">List users request latency during the December 2026 rollout</caption>
                  <thead><tr><th scope="col">Backend and date</th><th scope="col">Approx. requests</th><th scope="col">p95</th><th scope="col">p99</th></tr></thead>
                  <tbody>
                    <tr><th scope="row">PHP · Dec 5</th><td>9,076</td><td>155 ms</td><td>274 ms</td></tr>
                    <tr><th scope="row">Rust · Dec 6</th><td>3,229</td><td>73.9 ms</td><td>822 ms</td></tr>
                  </tbody>
                </table>
              </div>
              <p className="text-muted-foreground">Percentiles use request-duration histogram buckets pooled across reporting regions for each backend.
                Counts are estimates from request counters. Each backend served a different set of requests.</p>
            </div>
          </Section>
        )}
      </ContentColumn>
    </DocAsideRow>
  )
}
