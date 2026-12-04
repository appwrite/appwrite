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

/** The run is one second, replayed in real time. */
export const RUST_BENCHMARK_RUN_MS = 1000

/**
 * How far through its run the benchmark is `elapsedMs` after it started, from
 * 0 to 1. A frame can be stamped a moment before its run began, and the last
 * one after it ended.
 */
export function getRustBenchmarkProgress(elapsedMs: number): number {
  return Math.min(Math.max(elapsedMs / RUST_BENCHMARK_RUN_MS, 0), 1)
}

/**
 * Requests a platform has completed `elapsedMs` into the run. The run is drawn
 * at a steady rate, so the count ends on `requestsPerSecond`.
 */
export function getRustBenchmarkCount(
  result: RustBenchmarkResult,
  elapsedMs: number,
): number {
  return Math.round(
    result.requestsPerSecond * getRustBenchmarkProgress(elapsedMs),
  )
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
