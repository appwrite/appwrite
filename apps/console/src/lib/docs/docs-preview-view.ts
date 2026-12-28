export type DocsPreviewView = 'article' | 'menu'

/** Hubs with no standalone article; always render the menu. */
export const HUB_ONLY_MENU_SLUGS = new Set(['quick-starts', 'tutorials'])

export function resolveDocsPreviewView(
  slug: string,
  requested: DocsPreviewView = 'article',
): DocsPreviewView {
  if (requested === 'menu') return 'menu'
  if (HUB_ONLY_MENU_SLUGS.has(slug)) return 'menu'
  return 'article'
}
