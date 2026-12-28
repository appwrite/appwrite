import { Framework, type Models } from '@appwrite.io/console'

/** Public catalog project for site templates (use sdk.forConsole, not forProject admin mode). */
export const MARKETING_SITE_TEMPLATES_PROJECT_ID = 'console'

/** Default page size for the site template gallery (3-column grid; matches create wizard). */
export const SITE_TEMPLATE_GALLERY_DEFAULT_PAGE_SIZE = 9

/** Marketing product page: 4 columns × 2 rows. */
export const MARKETING_SITE_TEMPLATES_PAGE_SIZE = 8
export const MARKETING_SITE_TEMPLATES_COLUMNS = 4

/** @deprecated Use SITE_TEMPLATE_GALLERY_DEFAULT_PAGE_SIZE */
export const PRODUCT_SITES_TEMPLATES_PREVIEW_LIMIT = SITE_TEMPLATE_GALLERY_DEFAULT_PAGE_SIZE

/** Use case options for template filtering (must match the API's `useCases` values). */
export const SITE_TEMPLATE_USE_CASE_OPTIONS = [
  { value: 'all', label: 'All use cases' },
  { value: 'starter', label: 'Starter' },
  { value: 'ai', label: 'AI' },
  { value: 'portfolio', label: 'Portfolio' },
  { value: 'events', label: 'Events' },
  { value: 'ecommerce', label: 'Ecommerce' },
  { value: 'documentation', label: 'Documentation' },
  { value: 'blog', label: 'Blog' },
  { value: 'forms', label: 'Forms' },
  { value: 'dashboard', label: 'Dashboard' },
] as const

/**
 * A use case of the site templates. The API filters templates with queries
 * now, so the SDK no longer has an enum for it.
 */
export type SiteTemplateUseCase = Exclude<
  (typeof SITE_TEMPLATE_USE_CASE_OPTIONS)[number]['value'],
  'all'
>

const SITE_TEMPLATE_SCREENSHOT_PATH = '/images/sites/templates/'

/**
 * The API builds screenshot URLs from the instance's console hostname, but the
 * console itself bundles these images. Serving them from the console's own
 * origin keeps them working on self-hosted and local instances where the API's
 * configured hostname may not resolve or may point at a stale console build.
 */
export function normalizeSiteTemplateScreenshotUrl(
  url: string | undefined,
): string | undefined {
  if (!url) return url
  try {
    const { pathname } = new URL(url)
    return pathname.startsWith(SITE_TEMPLATE_SCREENSHOT_PATH) ? pathname : url
  } catch {
    return url
  }
}

export function getSiteTemplateScreenshotUrl(
  template: Pick<Models.TemplateSite, 'screenshotDark' | 'screenshotLight'>,
  isDark: boolean,
): string | undefined {
  return normalizeSiteTemplateScreenshotUrl(
    isDark ? template.screenshotDark : template.screenshotLight,
  )
}

export type SiteTemplateFrameworkOption = {
  value: Framework | 'all'
  label: string
}

/** Framework filter options from API framework list (same shape as create wizard). */
export function buildSiteTemplateFrameworkOptions(
  frameworks: Models.Framework[] | undefined,
): SiteTemplateFrameworkOption[] {
  const options: SiteTemplateFrameworkOption[] = [
    { value: 'all', label: 'All frameworks' },
  ]

  for (const framework of frameworks ?? []) {
    const value = Object.values(Framework).find((id) => id === framework.key)
    if (value) options.push({ value, label: framework.name })
  }

  return options
}
