import { describe, expect, test } from 'bun:test'
import { CONSOLE_PROFILES } from '@/lib/console-profiles'
import { UNLAUNCHED_MARKETING_PATHS } from '@/lib/marketing/marketing-page-paths'
import {
  getRustBenchmarkCount,
  getRustBenchmarkMultiplier,
  getRustBenchmarkProgress,
  getRustBenchmarkReach,
  RUST_BENCHMARK,
  type RustBenchmarkScenario,
} from '@/lib/marketing/rust-benchmark'

const SCENARIO: RustBenchmarkScenario = {
  id: 'read',
  label: 'Read a row',
  appwrite: { requestsPerSecond: 45_000, p99Ms: 3 },
  supabase: { requestsPerSecond: 12_000, p99Ms: 20 },
}

describe('Rust homepage launch gate', () => {
  test('cannot ship while the benchmark figures are samples', () => {
    const launched = CONSOLE_PROFILES.cloud.features.rustHome
    expect(launched && RUST_BENCHMARK.status === 'sample').toBe(false)
  })

  test('stays an unlaunched page for as long as its flag is off', () => {
    expect(UNLAUNCHED_MARKETING_PATHS.includes('/home3')).toBe(
      !CONSOLE_PROFILES.cloud.features.rustHome,
    )
  })

  test('is never on for self-hosted, which has no marketing site', () => {
    expect(CONSOLE_PROFILES['self-hosted'].features.rustHome).toBe(false)
  })
})

describe('Rust homepage benchmark', () => {
  test('gives both platforms a result for every scenario', () => {
    const ids = RUST_BENCHMARK.scenarios.map((scenario) => scenario.id)
    expect(ids.length).toBeGreaterThan(0)
    expect(new Set(ids).size).toBe(ids.length)
    for (const scenario of RUST_BENCHMARK.scenarios) {
      for (const platform of ['appwrite', 'supabase'] as const) {
        expect(scenario[platform].requestsPerSecond).toBeGreaterThan(0)
        expect(scenario[platform].p99Ms).toBeGreaterThan(0)
      }
    }
  })

  // The verdict under the meters reads "N× more requests". If a measured
  // scenario has Supabase ahead, give the verdict a line for that case rather
  // than dropping the scenario.
  test('has Appwrite ahead wherever the verdict says so', () => {
    for (const scenario of RUST_BENCHMARK.scenarios) {
      expect(getRustBenchmarkMultiplier(scenario)).toBeGreaterThan(1)
    }
  })

  test('rounds the multiplier to one decimal', () => {
    expect(getRustBenchmarkMultiplier(SCENARIO)).toBe(3.8)
  })

  // A frame can be stamped a moment before its run began, or after it ended.
  test('keeps a run between its first and its last moment', () => {
    expect(getRustBenchmarkProgress(-70)).toBe(0)
    expect(getRustBenchmarkProgress(0)).toBe(0)
    expect(getRustBenchmarkProgress(250)).toBe(0.25)
    expect(getRustBenchmarkProgress(1000)).toBe(1)
    expect(getRustBenchmarkProgress(1016)).toBe(1)
  })

  test('counts requests at a steady rate and stops at one second', () => {
    expect(getRustBenchmarkCount(SCENARIO.appwrite, -50)).toBe(0)
    expect(getRustBenchmarkCount(SCENARIO.appwrite, 0)).toBe(0)
    expect(getRustBenchmarkCount(SCENARIO.appwrite, 500)).toBe(22_500)
    expect(getRustBenchmarkCount(SCENARIO.appwrite, 1000)).toBe(45_000)
    expect(getRustBenchmarkCount(SCENARIO.appwrite, 4000)).toBe(45_000)
  })

  test('fills the faster lane and gives the other its share', () => {
    expect(getRustBenchmarkReach(SCENARIO, 'appwrite')).toBe(1)
    expect(getRustBenchmarkReach(SCENARIO, 'supabase')).toBeCloseTo(12 / 45)

    const behind: RustBenchmarkScenario = {
      ...SCENARIO,
      appwrite: SCENARIO.supabase,
      supabase: SCENARIO.appwrite,
    }
    expect(getRustBenchmarkReach(behind, 'supabase')).toBe(1)
    expect(getRustBenchmarkReach(behind, 'appwrite')).toBeCloseTo(12 / 45)
  })
})
