/**
 * The build CI checks and e2e serves: the steps of `build:node` without its
 * image settings. Steps that do not depend on each other overlap: the API
 * specs copy into dist/specs and the sitemap's thread fetch run while Vite
 * builds, since Vite empties only dist/client and dist/server.
 *
 * Run: bun run build
 */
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

try {
  await run('bun', 'run', 'generate:routes')
  await run('bun', 'run', 'generate:github-stars')
  await run('bun', 'run', 'generate:specs')
  await run('bun', 'run', 'generate:cover-manifest')
  await run('bun', 'run', 'generate:blog-manifest')

  // Imported only now: the sitemap reads the manifests generated above.
  const { generateSitemapFiles } = await import('../src/lib/sitemap/index.ts')
  const { writeSitemap } = await import('./generate-sitemap.ts')

  const specs = alongside(run('bun', 'run', 'generate:specs', '--copy'))
  const sitemap = alongside(generateSitemapFiles())

  await run('bunx', 'vite', 'build')
  await run('bun', 'run', 'prune:removed-blog-assets')
  await run('bun', 'run', 'scripts/check-prerender-styles.ts')
  // Vite copies public/ into dist/client, so the sitemap is written after it.
  console.log('$ write sitemap')
  await writeSitemap(await sitemap)
  await run('bun', 'run', 'generate:docs-exports')
  await specs
} catch (error) {
  for (const child of running) {
    child.kill()
  }
  console.error(error)
  process.exit(1)
}
