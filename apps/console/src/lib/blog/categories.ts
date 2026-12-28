import { resolveCategorySlug } from './category-slugs'
import type { BlogCategory, BlogPostMeta } from './types'

// Categories live apart from the post manifest in `./content`: route heads
// (blog, docs, threads) need category names, and route heads load with the
// route tree on every page. Keep this free of the full YAML parser (`frontmatter.ts`)
// so non-blog routes do not download 43 KB of js-yaml at boot.

const categoryFiles = import.meta.glob(
  '/src/content/blog/categories/*.markdoc',
  {
    query: '?raw',
    import: 'default',
    eager: true,
  },
) as Record<string, string>

function parseCategoryFrontmatterFields(raw: string): Record<string, string> {
  const fields: Record<string, string> = {}
  const lines = raw.split('\n')
  if (lines[0]?.trim() !== '---') return fields

  for (let i = 1; i < lines.length; i += 1) {
    const line = lines[i].trimEnd()
    if (line.trim() === '---') break
    const colon = line.indexOf(':')
    if (colon === -1) continue
    const key = line.slice(0, colon).trim()
    let value = line.slice(colon + 1).trim()
    if (
      (value.startsWith('"') && value.endsWith('"')) ||
      (value.startsWith("'") && value.endsWith("'"))
    ) {
      value = value.slice(1, -1)
    }
    if (key) fields[key] = value
  }
  return fields
}

function buildBlogCategory(modulePath: string, raw: string): BlogCategory {
  const fileName = modulePath.slice(modulePath.lastIndexOf('/') + 1)
  const slug = resolveCategorySlug(fileName.slice(0, -'.markdoc'.length))
  const fields = parseCategoryFrontmatterFields(raw)

  return {
    slug,
    name: fields.name || slug,
    description: fields.description ?? '',
    href: `/blog/categories/${slug}`,
  }
}

let allCategoriesCache: BlogCategory[] | null = null

function getLoadedCategories(): BlogCategory[] {
  if (!allCategoriesCache) {
    allCategoriesCache = Object.entries(categoryFiles)
      .map(([modulePath, raw]) => buildBlogCategory(modulePath, raw))
      .sort((a, b) => a.name.localeCompare(b.name))
  }
  return allCategoriesCache
}

export function getAllBlogCategories(): BlogCategory[] {
  return getLoadedCategories()
}

export function getBlogCategory(slug: string): BlogCategory | null {
  const resolvedSlug = resolveCategorySlug(slug)
  return (
    getLoadedCategories().find((category) => category.slug === resolvedSlug) ??
    null
  )
}

export function getPrimaryPostCategorySlug(post: BlogPostMeta): string {
  const firstCategory = post.category.split(',')[0]?.trim() ?? ''
  return resolveCategorySlug(firstCategory)
}

export function getPostCategoryLabel(post: BlogPostMeta): string {
  const slug = getPrimaryPostCategorySlug(post)
  const category = getBlogCategory(slug)
  if (category) return category.name

  return slug.replace(/-/g, ' ').replace(/\b\w/g, (char) => char.toUpperCase())
}
