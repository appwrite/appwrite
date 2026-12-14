/** Init page prerendered at build time to avoid per-request root SSR memory growth. */

export const INIT_PRERENDER_PATHS = ['/init'] as const

export function isInitPrerenderPath(path: string): boolean {
  return path.replace(/\/+$/, '') === '/init'
}

/** File under dist/client for `/init` (e.g. init/index.html). */
export function getInitPrerenderHtmlFile(urlPath: string): string | null {
  if (!isInitPrerenderPath(urlPath)) return null
  return 'init/index.html'
}

/** Candidate HTML files under dist/client for `/init` (subfolder index first, flat fallback). */
export function getInitPrerenderHtmlFileCandidates(
  urlPath: string,
): readonly string[] {
  const primary = getInitPrerenderHtmlFile(urlPath)
  if (!primary) return []
  return [primary, 'init.html']
}
