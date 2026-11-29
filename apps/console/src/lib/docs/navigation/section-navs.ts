import { isAgentDocsEnabled, isAgentDocsHref } from '../agent-docs-feature'
import {
  isAnalyticsDocsEnabled,
  isAnalyticsDocsHref,
} from '../analytics-docs-feature'
import { isMonitorsDocsEnabled } from '../monitors-docs-feature'
import { isReviewsDocsEnabled } from '../reviews-docs-feature'
import { isVideosDocsEnabled } from '../videos-docs-feature'
import { isBeepDocsEnabled, isBeepDocsHref } from '../beep-docs-feature'
import { isZeroDocsEnabled, isZeroDocsHref } from '../zero-docs-feature'
import type { DocsNavGroup, DocsNavTree } from '../types'
import { DOCS_LOCAL_SECTION_NAVS } from './local-sections'
import { DOCS_SECTION_NAVS, type DocsSectionNavConfig } from './sections'

function isNavGroup(item: DocsNavTree[number]): item is DocsNavGroup {
  return 'items' in item
}

function withoutHref(
  navigation: DocsNavTree,
  isHiddenHref: (href: string) => boolean,
): DocsNavTree {
  return navigation.flatMap((entry) => {
    if (isNavGroup(entry)) {
      const items = entry.items.filter((item) => !isHiddenHref(item.href))
      if (items.length === 0) return []
      return [{ ...entry, items }]
    }
    if (isHiddenHref(entry.href)) return []
    return [entry]
  })
}

/** Imported website docs plus vibes-native sections (local wins on duplicate prefix). */
export function getAllDocsSectionNavs(): DocsSectionNavConfig[] {
  const byPrefix = new Map<string, DocsSectionNavConfig>()
  for (const config of DOCS_SECTION_NAVS) {
    byPrefix.set(config.prefix, config)
  }
  for (const config of DOCS_LOCAL_SECTION_NAVS) {
    byPrefix.set(config.prefix, config)
  }

  let configs = Array.from(byPrefix.values())
  if (!isAgentDocsEnabled()) {
    configs = configs
      .filter((config) => config.prefix !== 'products/agent')
      .map((config) =>
        config.prefix === 'tooling/ai' || config.prefix === 'tooling'
          ? {
              ...config,
              navigation: withoutHref(config.navigation, isAgentDocsHref),
            }
          : config,
      )
  }

  if (!isAnalyticsDocsEnabled()) {
    configs = configs
      .filter((config) => config.prefix !== 'products/analytics')
      .map((config) =>
        config.prefix === 'products/auth'
          ? {
              ...config,
              navigation: withoutHref(config.navigation, isAnalyticsDocsHref),
            }
          : config,
      )
  }

  if (!isVideosDocsEnabled()) {
    configs = configs.filter((config) => config.prefix !== 'products/videos')
  }
  if (!isMonitorsDocsEnabled()) {
    configs = configs.filter((config) => config.prefix !== 'products/monitors')
  }

  if (!isReviewsDocsEnabled()) {
    configs = configs.filter((config) => config.prefix !== 'products/reviews')
  }

  if (!isBeepDocsEnabled()) {
    configs = configs.map((config) =>
      config.prefix === 'tooling'
        ? {
            ...config,
            navigation: withoutHref(config.navigation, isBeepDocsHref),
          }
        : config,
    )
  }

  if (!isZeroDocsEnabled()) {
    configs = configs.map((config) =>
      config.prefix === 'tooling/command-line'
        ? {
            ...config,
            navigation: withoutHref(config.navigation, isZeroDocsHref),
          }
        : config,
    )
  }

  return configs
    .map((config) =>
      config.prefix.startsWith('tooling/')
        ? {
            ...config,
            parent: { href: '/docs/tooling', label: 'Tooling' },
          }
        : config,
    )
    .sort((a, b) => a.prefix.localeCompare(b.prefix))
}
