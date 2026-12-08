import type { CoverLucideIconNode } from './lucide-icon-svg'

type LucideIconModule = {
  __iconNode?: CoverLucideIconNode
}

type LucideDynamicIconImports = Record<string, () => Promise<LucideIconModule>>

const DYNAMIC_ICON_IMPORTS_PATH =
  'lucide-react/dist/esm/dynamicIconImports.js'

let dynamicImportsPromise: Promise<LucideDynamicIconImports> | null = null

async function getDynamicIconImports(): Promise<LucideDynamicIconImports> {
  if (!dynamicImportsPromise) {
    dynamicImportsPromise = (
      import(/* @vite-ignore */ DYNAMIC_ICON_IMPORTS_PATH) as Promise<{
        default: LucideDynamicIconImports
      }>
    ).then((mod) => mod.default)
  }
  return dynamicImportsPromise
}

/**
 * Runtime fallback for non-Vite environments (unit tests, CLI scripts).
 * In Vite dev/build this module is replaced by `coverLucideIconsPlugin` with a
 * single lazy-loaded icon-node map so Rolldown does not emit ~3,200 per-icon chunks.
 */
export async function getCoverLucideIconNode(
  iconName: string,
): Promise<CoverLucideIconNode | null> {
  const dynamicIconImports = await getDynamicIconImports()
  if (!Object.hasOwn(dynamicIconImports, iconName)) return null
  const loader = dynamicIconImports[iconName]

  const mod = await loader()
  return mod.__iconNode?.length ? mod.__iconNode : null
}

export async function getCoverLucideIconNames(): Promise<string[]> {
  const dynamicIconImports = await getDynamicIconImports()
  return Object.keys(dynamicIconImports).sort()
}
