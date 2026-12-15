/**
 * Builds the console (both local/CI `bun run build` and production `FOR_SITES=true
 * bun run build:node`). Independent pre-build generators run in parallel, Vite
 * runs under Bun while sitemap generation (and optional specs copy) overlaps it,
 * and independent post-build steps finish in parallel.
 *
 * Run: bun run build
 */
import { rm } from 'node:fs/promises'
import type { Subprocess } from 'bun'

const running = new Set<Subprocess>()

function run(...command: string[]): Promise<void> {
  console.log(`$ ${command.join(' ')}`)
  const child = Bun.spawn(command, { stdout: 'inherit', stderr: 'inherit' })
  running.add(child)
  return child.exited.then((code) => {
    running.delete(child)
    if (code !== 0) {
      throw new Error(`${command.join(' ')} exited with ${code}`)
    }
  })
}

// A step that runs alongside others: its failure is handled where it is awaited.
function alongside<T>(step: Promise<T>): Promise<T> {
  step.catch(() => {})
  return step
}

const isSitesBuild = process.env.FOR_SITES === 'true'
// At runtime `specs-path.ts` resolves `node_modules/@appwrite.io/specs` first,
// so local/CI builds and Docker images (which ship prod node_modules) do not
// need to copy 186k spec files (~885 MB) into dist/specs.
const shouldCopySpecs = isSitesBuild && process.env.SKIP_SPECS_COPY !== '1'

try {
  await Promise.all([
    run('bun', 'run', 'generate:routes'),
    run('bun', 'run', 'generate:github-stars'),
    run('bun', 'run', 'generate:specs'),
    run('bun', 'run', 'generate:cover-manifest'),
    run('bun', 'run', 'generate:blog-manifest'),
    ...(isSitesBuild ? [rm('dist', { recursive: true, force: true })] : []),
  ])

  // Imported only now: the sitemap reads the manifests generated above.
  const { generateSitemapFiles } = await import('../src/lib/sitemap/index.ts')
  const { writeSitemap } = await import('./generate-sitemap.ts')

  const specs = shouldCopySpecs
    ? alongside(run('bun', 'run', 'generate:specs', '--copy'))
    : Promise.resolve()
  const sitemap = alongside(generateSitemapFiles())

  await run('bunx', '--bun', 'vite', 'build')

  await Promise.all([
    run('bun', 'run', 'prune:removed-blog-assets'),
    run('bun', 'run', 'scripts/check-prerender-styles.ts'),
    // Vite copies public/ into dist/client, so the sitemap is written after it.
    sitemap.then((files) => {
      console.log('$ write sitemap')
      return writeSitemap(files)
    }),
    run('bun', 'run', 'generate:docs-exports'),
    specs,
  ])
} catch (error) {
  for (const child of running) {
    child.kill()
  }
  console.error(error)
  process.exit(1)
}
