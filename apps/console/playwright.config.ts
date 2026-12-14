import 'dotenv/config'
import os from 'node:os'
import { devices, type PlaywrightTestConfig } from '@playwright/test'
import { env } from './e2e/config/env'
import { SERVER_ENV } from './e2e/config/server'
import { E2E_VIEWPORT } from './e2e/config/viewport'
import type { Options } from './e2e/fixtures'

const isCI = env.CI
const storageState = 'e2e/.auth/auth.json'
const port = env.E2E_PORT

const desktopChrome = {
  ...devices['Desktop Chrome'],
  viewport: E2E_VIEWPORT,
  screen: E2E_VIEWPORT,
}

const consoleDatabaseUse = {
  ...desktopChrome,
  storageState,
  liveApi: true,
  video: {
    mode: 'retain-on-failure' as const,
    size: E2E_VIEWPORT,
  },
  trace: 'retain-on-failure' as const,
  screenshot: 'only-on-failure' as const,
  actionTimeout: 20_000,
  navigationTimeout: 45_000,
}

const config: PlaywrightTestConfig<Options> = {
  timeout: 90_000,
  expect: {
    timeout: 15_000,
  },
  reportSlowTests: null,
  // CI prints failures to the log and uploads no report.
  reporter: isCI
    ? [['list'], ['github']]
    : [['html', { open: 'never', outputFolder: 'playwright-report' }]],
  retries: isCI ? 2 : 0,
  forbidOnly: isCI,
  // Scale CI workers with available vCPUs (respects cgroup/affinity limits: 4 on 4-vCPU, 6 on 8-vCPU, 2 on 2-vCPU).
  workers: isCI
    ? Math.min(6, Math.max(2, os.availableParallelism()))
    : undefined,
  testDir: 'e2e',
  outputDir: 'test-results',
  globalTeardown: './e2e/global-teardown.ts',
  use: {
    baseURL: `http://localhost:${port}/`,
    viewport: E2E_VIEWPORT,
    contextOptions: { screen: E2E_VIEWPORT },
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
  },
  projects: [
    {
      name: 'setup',
      testMatch: /auth\.setup\.ts/,
      timeout: 20 * 60_000,
      use: {
        ...desktopChrome,
        liveApi: true,
      },
    },
    {
      name: 'website',
      testMatch: /website\..*\.spec\.ts/,
      // Independent page checks: spread them over workers and CI shards.
      fullyParallel: true,
      use: {
        ...desktopChrome,
      },
    },
    {
      name: 'console',
      dependencies: ['setup'],
      // Smoke / read-only console specs only (exclude write database suites).
      testMatch:
        /console\.(?!mysql\.|postgres\.|tablesdb\.|documentsdb\.|vectorsdb\.|usage\.|mocked\.).*\.spec\.ts/,
      // Read-only checks; each worker runs a file's beforeAll discovery itself.
      fullyParallel: true,
      use: {
        ...desktopChrome,
        storageState,
        liveApi: true,
      },
    },
    {
      // Console flows that mock the Appwrite API at the network layer. No auth
      // setup: the specs fulfil `account.get` themselves.
      name: 'console-mocked',
      testMatch: /console\.mocked\..*\.spec\.ts/,
      // Each test mocks its own API, so tests spread over workers and CI shards.
      fullyParallel: true,
      use: {
        ...desktopChrome,
      },
    },
    {
      name: 'console-usage',
      dependencies: ['setup'],
      testMatch: /console\.usage\.spec\.ts/,
      // The usage API is mocked; each worker discovers the project itself.
      fullyParallel: true,
      use: {
        ...desktopChrome,
        storageState,
        liveApi: true,
      },
    },
    {
      // Local-only, like console-usage-live: it needs a self-hosted *backend*,
      // not just a self-hosted build. CI only has the cloud endpoint, and a
      // self-hosted bundle pointed at cloud cannot even get through auth.setup.
      // Run with `bun run e2e:usage-self-hosted` against a local instance.
      name: 'self-hosted-usage',
      dependencies: ['setup'],
      testMatch: /self-hosted\.usage\.spec\.ts/,
      use: {
        ...desktopChrome,
        storageState,
        liveApi: true,
      },
    },
    {
      // Local-only, same as self-hosted-usage: needs a self-hosted backend where
      // the test account belongs to several organizations.
      // Run with `bun run e2e:organizations-self-hosted`.
      name: 'self-hosted-organizations',
      dependencies: ['setup'],
      testMatch: /self-hosted\.organizations\.spec\.ts/,
      use: {
        ...desktopChrome,
        storageState,
        liveApi: true,
      },
    },
    {
      name: 'console-usage-live',
      dependencies: ['setup'],
      testMatch: /console\.usage\.live\.spec\.ts/,
      fullyParallel: false,
      workers: 1,
      use: consoleDatabaseUse,
    },
    {
      name: 'console-mysql',
      dependencies: ['setup'],
      testMatch: /console\.mysql\.spec\.ts/,
      timeout: 25 * 60_000,
      fullyParallel: false,
      workers: 1,
      // Dedicated provision waits are long; retries re-create DBs and stack those waits.
      retries: 0,
      use: consoleDatabaseUse,
    },
    {
      name: 'console-postgres',
      dependencies: ['setup'],
      testMatch: /console\.postgres\.spec\.ts/,
      timeout: 25 * 60_000,
      fullyParallel: false,
      workers: 1,
      // Dedicated provision waits are long; retries re-create DBs and stack those waits.
      retries: 0,
      use: consoleDatabaseUse,
    },
    {
      name: 'console-tablesdb',
      dependencies: ['setup'],
      testMatch: /console\.tablesdb\.spec\.ts/,
      timeout: 20 * 60_000,
      fullyParallel: false,
      workers: 1,
      use: consoleDatabaseUse,
    },
    {
      name: 'console-documentsdb',
      dependencies: ['setup'],
      testMatch: /console\.documentsdb\.spec\.ts/,
      timeout: 25 * 60_000,
      fullyParallel: false,
      workers: 1,
      // Dedicated provision waits are long; retries re-create DBs and stack those waits.
      retries: 0,
      use: consoleDatabaseUse,
    },
    {
      name: 'console-vectorsdb',
      dependencies: ['setup'],
      testMatch: /console\.vectorsdb\.spec\.ts/,
      timeout: 25 * 60_000,
      fullyParallel: false,
      workers: 1,
      // Dedicated provision waits are long; retries re-create DBs and stack those waits.
      retries: 0,
      use: consoleDatabaseUse,
    },
  ],
  webServer: {
    reuseExistingServer: !isCI,
    timeout: 180_000,
    env: SERVER_ENV,
    // Set E2E_SKIP_BUILD=1 to reuse an existing `dist/`, such as one from
    // `bun run e2e:build` (faster local iteration).
    command:
      process.env.E2E_SKIP_BUILD === '1'
        ? `PORT=${port} bun run start`
        : `bun run build && PORT=${port} bun run start`,
    port,
  },
}

export default config
