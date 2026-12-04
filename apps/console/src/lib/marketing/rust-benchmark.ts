/**
 * The hero benchmark on the Rust homepage (`/home3`): Appwrite on Rust against
 * Supabase, each serving the same workload for one second.
 *
 * While `status` is `'sample'` the figures only shape the design. Nobody
 * measured them, the hero says so, and the page stays behind the `rustHome`
 * launch flag (`tests/unit/rust-home.test.ts` fails if the flag ships on with
 * them). A measured run replaces them at launch and must say where it ran and
 * link to how to reproduce it.
 */

export type RustBenchmarkResult = {
  /** Requests completed in one second at the load both platforms were given. */
  requestsPerSecond: number
  /** 99th percentile latency, in milliseconds. */
  p99Ms: number
}

export type RustBenchmarkScenario = {
  id: 'read' | 'write' | 'list' | 'file'
  /** Translated where it renders. */
  label: string
  appwrite: RustBenchmarkResult
  supabase: RustBenchmarkResult
}

export type RustBenchmark =
  | { status: 'sample'; scenarios: readonly RustBenchmarkScenario[] }
  | {
      status: 'measured'
      /** Hardware and tooling of the run, as one short line. Translated where it renders. */
      environment: string
      /** The write-up with the scripts and the raw results. */
      methodHref: string
      scenarios: readonly RustBenchmarkScenario[]
    }

/** Round on purpose: sample figures, not a measurement. */
export const RUST_BENCHMARK: RustBenchmark = {
  status: 'sample',
  scenarios: [
    {
      id: 'read',
      label: 'Read a row',
      appwrite: { requestsPerSecond: 48_000, p99Ms: 3 },
      supabase: { requestsPerSecond: 8_000, p99Ms: 24 },
    },
    {
      id: 'write',
      label: 'Write a row',
      appwrite: { requestsPerSecond: 21_000, p99Ms: 6 },
      supabase: { requestsPerSecond: 5_000, p99Ms: 40 },
    },
    {
      id: 'list',
      label: 'List rows',
      appwrite: { requestsPerSecond: 30_000, p99Ms: 5 },
      supabase: { requestsPerSecond: 6_000, p99Ms: 32 },
    },
    {
      id: 'file',
      label: 'Serve a file',
      appwrite: { requestsPerSecond: 36_000, p99Ms: 4 },
      supabase: { requestsPerSecond: 9_000, p99Ms: 18 },
    },
  ],
}

/** How many times Supabase's requests Appwrite completed, rounded to one decimal. */
export function getRustBenchmarkMultiplier(
  scenario: RustBenchmarkScenario,
): number {
  const ratio =
    scenario.appwrite.requestsPerSecond / scenario.supabase.requestsPerSecond
  return Math.round(ratio * 10) / 10
}

/**
 * Requests a platform has completed `elapsedMs` into the one-second run. The
 * run is drawn at a steady rate, so the count ends on `requestsPerSecond`.
 */
export function getRustBenchmarkCount(
  result: RustBenchmarkResult,
  elapsedMs: number,
): number {
  const progress = Math.min(Math.max(elapsedMs / 1000, 0), 1)
  return Math.round(result.requestsPerSecond * progress)
}

/**
 * How far along its lane a platform's meter reaches, from 0 to 1: the fastest
 * platform of the scenario fills the lane in the second, the other its share.
 */
export function getRustBenchmarkReach(
  scenario: RustBenchmarkScenario,
  platform: 'appwrite' | 'supabase',
): number {
  const fastest = Math.max(
    scenario.appwrite.requestsPerSecond,
    scenario.supabase.requestsPerSecond,
  )
  return scenario[platform].requestsPerSecond / fastest
}
