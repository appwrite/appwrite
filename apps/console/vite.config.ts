import { spawn } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { cp, mkdir } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig, type UserConfig } from 'vite'
import { tanstackStart } from '@tanstack/react-start/plugin/vite'
import viteReact from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import devtoolsJson from 'vite-plugin-devtools-json'
import { docsContentHmrPlugin } from './src/lib/docs/vite-docs-content-hmr-plugin'
import { silenceAbortedSsrPlugin } from './src/lib/vite/silence-aborted-ssr-plugin'
import {
  getAllMarketingPrerenderPaths,
  getSitesPrerenderBuildSummary,
  isMarketingPrerenderPath,
} from './src/lib/marketing/marketing-build-paths'
import { getSitesPrerenderConcurrency } from './src/lib/marketing/sites-prerender-scope'
import {
  INIT_PRERENDER_PATHS,
  isInitPrerenderPath,
} from './src/lib/init/init-prerender-paths'

const projectRoot = path.dirname(fileURLToPath(import.meta.url))
const srcRoot = path.resolve(projectRoot, 'src')
const decimalJsLightShim = path.resolve(
  projectRoot,
  'src/lib/shims/decimal-js-light.ts',
)
const decimalJsShim = path.resolve(projectRoot, 'src/lib/shims/decimal-js.ts')
const nextThemesShim = path.resolve(
  projectRoot,
  'src/lib/shims/next-themes.tsx',
)
const coverLucideIconNodesPath = path
  .resolve(projectRoot, 'src/lib/cover-generator/lucide-icon-nodes.ts')
  .replaceAll('\\', '/')

/**
 * Replaces `lucide-icon-nodes.ts` with a single lazy-loaded module containing
 * every lucide-react icon's `__iconNode` geometry. Without this, importing
 * `lucide-react/dist/esm/dynamicIconImports.js` emits ~1,636 separate JS chunks
 * in both the client and SSR builds (~3,272 chunks total).
 */
function coverLucideIconsPlugin() {
  let cachedCode: string | null = null

  function buildModuleCode(): string {
    if (cachedCode) return cachedCode

    const lucideEsmDir = path.resolve(
      projectRoot,
      'node_modules/lucide-react/dist/esm',
    )
    const dynamicImportsSource = readFileSync(
      path.join(lucideEsmDir, 'dynamicIconImports.js'),
      'utf8',
    )
    const entryPattern =
      /"([^"]+)":\s*\(\)\s*=>\s*import\(['"]\.\/icons\/([^'"]+)['"]\)/g

    const varByFile = new Map<string, string>()
    const declarations: string[] = []
    const entries: string[] = []

    for (const match of dynamicImportsSource.matchAll(entryPattern)) {
      const iconName = match[1]!
      const iconFile = match[2]!
      let varName = varByFile.get(iconFile)
      if (!varName) {
        const iconSource = readFileSync(
          path.join(lucideEsmDir, 'icons', iconFile),
          'utf8',
        )
        const nodeMatch = iconSource.match(/const __iconNode = (\[[\s\S]*?\]);/)
        if (!nodeMatch) continue
        varName = `_${varByFile.size}`
        varByFile.set(iconFile, varName)
        declarations.push(`const ${varName} = ${nodeMatch[1]};`)
      }
      entries.push(`${JSON.stringify(iconName)}:${varName}`)
    }

    if (entries.length === 0) {
      throw new Error(
        'cover-lucide-icons: failed to extract icon nodes from lucide-react',
      )
    }

    cachedCode = [
      ...declarations,
      `const ICONS = {${entries.join(',')}};`,
      'const NAMES = Object.keys(ICONS).sort();',
      'export async function getCoverLucideIconNode(iconName: string) {',
      '  if (!Object.hasOwn(ICONS, iconName)) return null;',
      '  const node = ICONS[iconName as keyof typeof ICONS];',
      '  return node.length ? node : null;',
      '}',
      'export async function getCoverLucideIconNames() {',
      '  return NAMES;',
      '}',
    ].join('\n')

    return cachedCode
  }

  return {
    name: 'cover-lucide-icons',
    enforce: 'pre' as const,
    load(id: string) {
      const cleanId = id.split('?', 1)[0]!.replaceAll('\\', '/')
      if (cleanId === coverLucideIconNodesPath) {
        return buildModuleCode()
      }
      return null
    },
  }
}

async function copyPublicDirFast(
  publicDir: string,
  outDir: string,
): Promise<void> {
  if (!existsSync(publicDir)) return
  await mkdir(outDir, { recursive: true })

  if (process.platform === 'linux') {
    const ok = await new Promise<boolean>((resolve) => {
      const child = spawn(
        'cp',
        ['-a', '--reflink=auto', `${publicDir}/.`, outDir],
        { stdio: 'ignore' },
      )
      child.on('error', () => resolve(false))
      child.on('close', (code) => resolve(code === 0))
    })
    if (ok) return
  }

  await cp(publicDir, outDir, { recursive: true })
}

/**
 * Copies `public/` into `dist/client` using native `cp -a --reflink=auto`
 * asynchronously while the SSR environment builds, avoiding Vite's slower
 * single-threaded JS file copy over ~3,800 static files (~314 MB).
 */
function fastCopyPublicDirPlugin() {
  const publicDir = path.resolve(projectRoot, 'public')
  let copyPromise: Promise<void> | null = null

  return {
    name: 'fast-copy-public-dir',
    apply: 'build' as const,
    closeBundle() {
      const envName = (this as { environment?: { name?: string } }).environment
        ?.name
      if (envName === 'client') {
        const outDir = path.resolve(projectRoot, 'dist', 'client')
        copyPromise = copyPublicDirFast(publicDir, outDir)
        copyPromise.catch(() => {})
      } else if (copyPromise) {
        const pending = copyPromise
        copyPromise = null
        return pending
      }
    },
  }
}

/**
 * Fail the client build when Rolldown emits empty hashed JS/CSS assets.
 * Empty re-export wrappers produce 0-byte chunks that other routes still import;
 * if the server skips them, the SPA fallback returns HTML and browsers throw MIME errors.
 */
function rejectEmptyBuildAssetsPlugin() {
  return {
    name: 'reject-empty-build-assets',
    apply: 'build' as const,
    generateBundle(
      _options: unknown,
      bundle: Record<
        string,
        {
          type: string
          fileName: string
          code?: string
          source?: string | Uint8Array
        }
      >,
    ) {
      const empty = Object.values(bundle).filter((item) => {
        if (item.type !== 'chunk' && item.type !== 'asset') return false
        if (!/\.(?:m?js|cjs|css)$/i.test(item.fileName)) return false
        if (item.type === 'chunk') return (item.code?.length ?? 0) === 0
        const source = item.source
        if (typeof source === 'string') return source.length === 0
        return source != null && source.byteLength === 0
      })
      if (empty.length === 0) return
      const names = empty.map((item) => item.fileName).join(', ')
      throw new Error(
        `Build emitted empty asset(s): ${names}. Remove empty re-export wrappers (import the real module directly).`,
      )
    },
  }
}
function getInitPrerenderPageEntries() {
  return INIT_PRERENDER_PATHS.map((path) => ({
    path,
    prerender: { enabled: true },
  }))
}

function getTanstackStartSitesOptions() {
  const prerenderConcurrency = getSitesPrerenderConcurrency()
  console.log(
    `[sites] ${getSitesPrerenderBuildSummary()} concurrency=${String(prerenderConcurrency)}`,
  )

  return {
    prerender: {
      enabled: true,
      crawlLinks: false,
      concurrency: prerenderConcurrency,
      failOnError: true,
      filter: ({ path }: { path: string }) =>
        isMarketingPrerenderPath(path) || isInitPrerenderPath(path),
    },
    pages: [
      ...getAllMarketingPrerenderPaths().map((path) => ({
        path,
        prerender: { enabled: true },
      })),
      ...getInitPrerenderPageEntries(),
    ],
  }
}

/**
 * Boot chunks: what every page downloads before it can render.
 *
 * `route-tree` holds `routeTree.gen`, every route file's non-split half (route
 * options: `beforeLoad`, `head`, `validateSearch`) and the app code those
 * import, so the router boots from one file instead of 500 route stubs. Route
 * loaders and components are split out by `splitRouteLoaders` below and load
 * with the page that uses them.
 *
 * A group also takes the dependencies of the modules it matches, so without the
 * `vendor` group React, the router and the whole Appwrite SDK land in
 * `route-tree` too, and every release (the app changes several times a day)
 * makes every visitor download them again. `vendor` runs first and keeps those
 * libraries in a chunk of their own, whose content only changes when a
 * dependency is upgraded or the app starts using more of it.
 *
 * It is one chunk on purpose. The boot files download next to the stylesheet
 * and the fonts, and a server that shares the connection evenly between
 * streams gives the stylesheet a smaller share for every extra file: four
 * vendor chunks painted `/docs` a second later than one on slow 4G.
 *
 * `BOOT_VENDOR_PACKAGES` lists whole packages the boot path needs in full. Do
 * not add:
 * - a package that pages import piecemeal (`lucide-react`, `date-fns`,
 *   `@radix-ui/*`): the group takes every module of the package the app uses
 *   anywhere, so all of it would join the boot path;
 * - a package that imports app code (`@tanstack/react-start` loads the router
 *   entry): the app would follow it into the vendor chunk.
 */
const BOOT_VENDOR_PACKAGES = new Set([
  'react',
  'react-dom',
  'scheduler',
  '@appwrite.io/console',
  'json-bigint',
  'bignumber.js',
  '@tanstack/history',
  '@tanstack/query-core',
  '@tanstack/react-query',
  '@tanstack/react-router',
  '@tanstack/react-store',
  '@tanstack/router-core',
  '@tanstack/store',
  'seroval',
  'seroval-plugins',
  'zod',
  'sonner',
  'tailwind-merge',
  'clsx',
  'class-variance-authority',
])

/** `react` for `/x/node_modules/react/index.js`, `@scope/name` for scoped ones. */
function getNodeModulePackage(id: string): string | null {
  const normalized = id.replaceAll('\\', '/')
  const marker = '/node_modules/'
  const idx = normalized.lastIndexOf(marker)
  if (idx === -1) return null
  const segments = normalized.slice(idx + marker.length).split('/')
  const scoped = segments[0]?.startsWith('@')
  return (scoped ? segments.slice(0, 2) : segments.slice(0, 1)).join('/')
}

function isRouteTreeModule(id: string): boolean {
  const normalized = id.replaceAll('\\', '/')
  if (normalized.includes('?')) return false
  if (normalized.endsWith('/src/routeTree.gen.ts')) return true
  const marker = '/src/routes/'
  const idx = normalized.indexOf(marker)
  if (idx === -1) return false
  return normalized.endsWith('.tsx') || normalized.endsWith('.ts')
}

function splitRouteLoaders({
  routeId,
}: {
  routeId: string
}):
  | Array<
      Array<
        | 'loader'
        | 'component'
        | 'pendingComponent'
        | 'errorComponent'
        | 'notFoundComponent'
      >
    >
  | undefined {
  if (routeId === '__root__') return undefined
  // Keep `/` loader in the route tree so signed-in users redirect to the
  // console without waiting on a chunk, while splitting the homepage component
  // so non-homepage routes never download HomeView at boot.
  if (routeId === '/_marketing/') {
    return [
      ['component', 'pendingComponent'],
      ['errorComponent'],
      ['notFoundComponent'],
    ]
  }
  return [
    ['loader', 'component', 'pendingComponent'],
    ['errorComponent'],
    ['notFoundComponent'],
  ]
}

function getTanstackStartCloudOptions() {
  return {
    prerender: {
      enabled: true,
      crawlLinks: false,
      filter: ({ path }: { path: string }) => isInitPrerenderPath(path),
      concurrency: 1,
      failOnError: true,
    },
    pages: getInitPrerenderPageEntries(),
  }
}

export default defineConfig(async ({ command }): Promise<UserConfig> => {
  const isSitesBuild = process.env.FOR_SITES === 'true'
  // Source-map upload is a build-time concern, gated only on the auth token.
  // The runtime Sentry DSN is injected via runtime config (see runtime-config.ts).
  const sentryPlugins = process.env.SENTRY_AUTH_TOKEN
    ? [
        (await import('@sentry/tanstackstart-react/vite')).sentryTanstackStart({
          org: 'appwrite',
          project: 'console-v4',
          authToken: process.env.SENTRY_AUTH_TOKEN,
        }),
      ]
    : []

  return {
    base: process.env.CDN_ORIGIN
      ? `${process.env.CDN_ORIGIN.replace(/\/$/, '')}/`
      : '/',
    plugins: [
      silenceAbortedSsrPlugin(),
      coverLucideIconsPlugin(),
      tailwindcss(),
      tanstackStart({
        router: {
          basepath: '/',
          codeSplittingOptions: { splitBehavior: splitRouteLoaders },
        },
        ...(isSitesBuild
          ? getTanstackStartSitesOptions()
          : getTanstackStartCloudOptions()),
      }),
      ...(command === 'serve' ? [devtoolsJson()] : []),
      viteReact(),
      docsContentHmrPlugin(),
      rejectEmptyBuildAssetsPlugin(),
      fastCopyPublicDirPlugin(),
      ...sentryPlugins,
    ],
    server: {
      host: '::',
      allowedHosts: true,
      hmr: true,
      // TanStack Router writes this file; watching it retriggers generation in a loop.
      watch: {
        ignored: ['**/src/routeTree.gen.ts'],
      },
    },
    resolve: {
      dedupe: ['react', 'react-dom', 'use-sync-external-store'],
      alias: [
        {
          find: /^@\//,
          replacement: `${srcRoot}/`,
        },
        {
          find: /^decimal\.js-light$/,
          replacement: decimalJsLightShim,
        },
        {
          find: /^decimal\.js$/,
          replacement: decimalJsShim,
        },
        {
          find: /^next-themes$/,
          replacement: nextThemesShim,
        },
      ],
    },
    optimizeDeps: {
      // Recharts uses decimal.js (via victory-vendor/d3-scale) for tick calculations.
      // Force ESM interop so `new Decimal()` works when pre-bundled.
      needsInterop: [
        'decimal.js',
        'decimal.js-light',
        // Appwrite console SDK default-imports this CJS package from dist/esm/sdk.js.
        'json-bigint',
        // CJS shim entries: named ESM imports fail unless pre-bundled with interop.
        // with-selector: recharts / @tanstack/react-store.
        // shim: @radix-ui/react-use-is-hydrated (pulled in by excluded Avatar).
        'use-sync-external-store/shim',
        'use-sync-external-store/shim/with-selector.js',
      ],
      include: [
        'decimal.js',
        'decimal.js-light',
        'recharts',
        'use-sync-external-store',
        'use-sync-external-store/shim',
        'use-sync-external-store/shim/with-selector.js',
        // Pre-bundle so json-bigint gets a default export shim and the console SDK stays in sync
        // with the installed @appwrite.io/console version. Clear node_modules/.vite after SDK bumps.
        '@appwrite.io/console',
        'json-bigint',
      ],
      // Serve TanStack store/router packages as native ESM. Pre-bundling cached an
      // older @tanstack/react-store without createAtom when router upgraded first, and
      // discovering @tanstack/router-core mid-session rewrites hashed React chunks.
      exclude: [
        '@tanstack/react-store',
        '@tanstack/store',
        '@tanstack/router-core',
        '@tanstack/history',
        'sharp',
        // Pre-bundling inlines nested @radix-ui copies and can load a second React
        // instance, breaking hooks (useState of null) in ScrollArea / Avatar / Drawer.
        '@radix-ui/react-scroll-area',
        '@radix-ui/react-avatar',
        '@radix-ui/react-dialog',
        'vaul',
      ],
    },
    ssr: {
      // Keep native/heavy packages external; bundle recharts + its Redux chain so
      // Appwrite Sites ModClean cannot strip @reduxjs/toolkit's .mjs files from
      // node_modules (runtime then fails with Cannot find module …modern.mjs).
      external: [
        'sharp',
        'prismjs',
        'three',
        'three-globe',
        '@react-three/fiber',
        '@react-three/drei',
      ],
      // Sites builds bundle every other dependency too: Appwrite Sites prunes
      // node_modules when packaging and dropped packages the server imports at
      // runtime (h3-v2, then react-dom), so previews crashed on start.
      noExternal: isSitesBuild
        ? true
        : [
            'recharts',
            '@reduxjs/toolkit',
            'react-redux',
            'immer',
            'reselect',
            'redux',
            'redux-thunk',
          ],
    },
    preview: {
      port: 4173,
      host: '::',
    },
    environments: {
      client: {
        build: {
          rolldownOptions: {
            output: {
              // See BOOT_VENDOR_PACKAGES: the vendor group first, then the route tree.
              advancedChunks: {
                groups: [
                  {
                    name: 'vendor',
                    test: (id: string) =>
                      BOOT_VENDOR_PACKAGES.has(getNodeModulePackage(id) ?? ''),
                    priority: 2,
                  },
                  {
                    name: 'route-tree',
                    test: isRouteTreeModule,
                    priority: 1,
                  },
                ],
              },
            },
          },
        },
      },
    },
    build: {
      outDir: 'dist',
      copyPublicDir: false,
      reportCompressedSize: false,
      // Keep Vite's dynamic-import modulepreload enabled so SPA route clicks
      // (Console, Auth, Databases, Storage) download their transitive chunks
      // in 1 parallel RTT instead of chasing a 5–6 hop serial waterfall. Skip
      // the legacy modulepreload polyfill (all supported browsers implement it).
      modulePreload: { polyfill: false },
      sourcemap: isSitesBuild
        ? false
        : process.env.SENTRY_AUTH_TOKEN
          ? 'hidden'
          : false,
    },
  }
})
