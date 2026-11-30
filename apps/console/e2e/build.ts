/**
 * Builds the console exactly as the Playwright web server would, so a run can
 * build ahead of time and start with E2E_SKIP_BUILD=1.
 */
import { SERVER_ENV } from './config/server'

if (!SERVER_ENV.VITE_APPWRITE_ENDPOINT) {
  console.error('VITE_APPWRITE_ENDPOINT is required to build the e2e console')
  process.exit(1)
}

const { exitCode } = Bun.spawnSync(['bun', 'run', 'build'], {
  env: { ...process.env, ...SERVER_ENV },
  stdout: 'inherit',
  stderr: 'inherit',
})

process.exit(exitCode ?? 1)
