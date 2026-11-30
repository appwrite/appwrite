/**
 * Builds the console exactly as the Playwright web server would, so a run can
 * build ahead of time and start with E2E_SKIP_BUILD=1.
 */
import { SERVER_ENV } from './config/server'

const { exitCode } = Bun.spawnSync(['bun', 'run', 'build'], {
  env: { ...process.env, ...SERVER_ENV },
  stdout: 'inherit',
  stderr: 'inherit',
})

process.exit(exitCode ?? 1)
