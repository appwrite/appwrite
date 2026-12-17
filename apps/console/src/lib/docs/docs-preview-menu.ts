import { getAllDocsSectionNavs } from './navigation/section-navs'
import {
  HUB_ONLY_MENU_SLUGS,
  resolveDocsPreviewView,
  type DocsPreviewView,
} from './docs-preview-view'

export { resolveDocsPreviewView, type DocsPreviewView }

export function canShowDocsPreviewMenu(slug: string): boolean {
  if (!slug) return false
  if (HUB_ONLY_MENU_SLUGS.has(slug)) return true
  return getAllDocsSectionNavs().some((config) => config.prefix === slug)
}

export type DocsPreviewMenuMeta = {
  title: string
  description?: string
}

const PREVIEW_HUB_META: Record<string, DocsPreviewMenuMeta> = {
  'quick-starts': {
    title: 'Quick start',
    description:
      'Get started with your favorite framework and language in just a few clicks.',
  },
  tutorials: {
    title: 'Tutorials',
    description:
      'Follow a simple tutorial to get started with Appwrite in your preferred framework quickly and easily.',
  },
}

export function getDocsPreviewMenuMeta(slug: string): DocsPreviewMenuMeta | null {
  if (!canShowDocsPreviewMenu(slug)) return null

  const hubMeta = PREVIEW_HUB_META[slug]
  if (hubMeta) return hubMeta

  const config = getAllDocsSectionNavs().find((entry) => entry.prefix === slug)
  if (!config) return null

  return { title: config.parent.label }
}
