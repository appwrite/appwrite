import {
  COVER_IMAGE_FORMATS,
  getDefaultCoverSize,
  isCoverTemplateId,
  type CoverImageFormat,
  type CoverTemplateId,
} from '@/lib/cover-generator/constants'
import {
  DEFAULT_COVER_THEME_ID,
  resolveCoverThemeId,
  type CoverThemeId,
} from '@/lib/cover-generator/themes'
import {
  formatCoverEyebrow,
  parseBooleanParam,
  parseNumberParam,
  stripCoverTitleSuffix,
} from '@/lib/cover-generator/text-utils'
import type { CoverRenderData, CoverScreenshotAngled3DFields, CoverScreenshotFields } from '@/lib/cover-generator/types'
import {
  COVER_SCREENSHOT_FRAME_HEIGHT,
  COVER_SCREENSHOT_FRAME_WIDTH,
} from '@/lib/cover-generator/cover-frame-width'
import {
  COVER_SCREENSHOT_ANGLED_3D_DEFAULTS,
  COVER_SCREENSHOT_ANGLED_3D_LIMITS,
} from '@/lib/perspective-screenshot-card/constants'
import {
  COVER_CARDS_ANGLED_3D_DEFAULTS,
  COVER_CARDS_ANGLED_GRID,
  getCoverCardsAngledIconKeys,
  getCoverCardsAngledIconVisibilityKey,
  parseCoverCardsAngledIconVisibility,
} from '@/lib/cover-generator/cards-angled/constants'
import {
  COVER_TABLE_DEFAULT_FRAME_WIDTH_PERCENT,
  COVER_TABLE_GRID,
  getCoverTableCellKey,
  getCoverTableHeaderKeys,
} from '@/lib/cover-generator/table/constants'
import {
  COVER_CHART,
  COVER_CHART_DEFAULT_FRAME_WIDTH_PERCENT,
  getCoverChartLabelKeys,
  getCoverChartValueKeys,
} from '@/lib/cover-generator/chart/constants'
import {
  COVER_CLI_CODE_DEFAULT_FRAME_WIDTH_PERCENT,
  DEFAULT_CLI_CODE,
  DEFAULT_CLI_TERMINAL_ICON,
  DEFAULT_CLI_TERMINAL_TITLE,
} from '@/lib/cover-generator/cli-code/constants'
import {
  COVER_CODE_SNIPPET_DEFAULT_FRAME_WIDTH_PERCENT,
  COVER_CODE_SNIPPET_FONT_SIZE,
  DEFAULT_CODE_SNIPPET,
  DEFAULT_CODE_SNIPPET_TITLE,
  parseCoverCodeSnippetLanguage,
} from '@/lib/cover-generator/code-snippet/constants'
import { COVER_MILESTONE_DEFAULTS } from '@/lib/cover-generator/milestone/constants'
import { COVER_VERSION_DEFAULTS } from '@/lib/cover-generator/version/constants'
import { isCoverExtraTemplateId } from '@/lib/cover-generator/extra-templates/ids'
import { parseCoverExtraTemplateData } from '@/lib/cover-generator/extra-templates/parse'

function parseCoverTitle(
  value: string | null | undefined,
  fallback: string,
): string {
  return stripCoverTitleSuffix(value?.trim() || fallback) || fallback
}

function parseCoverOptionalText(
  value: string | null | undefined,
): string | undefined {
  const raw = value?.trim()
  if (!raw) return undefined
  return stripCoverTitleSuffix(raw) || undefined
}

function parseCoverMilestoneFields(searchParams: URLSearchParams) {
  return {
    stat: searchParams.get('stat')?.trim() || COVER_MILESTONE_DEFAULTS.stat,
    statLabel: searchParams.get('statLabel')?.trim() || undefined,
    title: parseCoverTitle(searchParams.get('title'), COVER_MILESTONE_DEFAULTS.title),
    subtitle: searchParams.get('subtitle')?.trim() || undefined,
    eyebrow: formatCoverEyebrow(searchParams.get('eyebrow') ?? undefined),
  }
}

function parseCoverVersionNumberFields(searchParams: URLSearchParams) {
  return {
    version: searchParams.get('version')?.trim() || COVER_VERSION_DEFAULTS.version,
    eyebrow: formatCoverEyebrow(
      searchParams.get('eyebrow') ?? COVER_VERSION_DEFAULTS.eyebrow,
    ),
  }
}

function parseCoverVersionTitleFields(searchParams: URLSearchParams) {
  return {
    ...parseCoverVersionNumberFields(searchParams),
    title: parseCoverTitle(searchParams.get('title'), COVER_VERSION_DEFAULTS.title),
  }
}

export const DEFAULT_COVER_VALUES = {
  template: 'simple-title' satisfies CoverTemplateId,
  theme: DEFAULT_COVER_THEME_ID satisfies CoverThemeId,
  format: 'png' satisfies CoverImageFormat,
  ...getDefaultCoverSize(),
  title: 'Build like a team of hundreds',
  subtitle: 'The open-source developer platform',
  eyebrow: 'Cover generator',
  connector: '×',
  iconSize: 120,
  integrationIconSize: 140,
  titleIconSize: 80,
  titleIconTitle: 'Auth',
  /** Two-line screenshot default: the `\n` shows the explicit break in thumbnails. */
  screenshotTwoLineTitle: 'Build like a team\nof hundreds',
  titleIconIcon: 'lucide:users',
  zoom: 1,
  focusX: 0,
  focusY: 0,
  frameWidthPercent: COVER_SCREENSHOT_FRAME_WIDTH.flatDefaultPercent,
  frameHeightPercent: COVER_SCREENSHOT_FRAME_HEIGHT.defaultPercent,
  screenshotAngledFrameWidthPercent: COVER_SCREENSHOT_FRAME_WIDTH.angledDefaultPercent,
  screenshotSideFrameWidthPercent: COVER_SCREENSHOT_FRAME_WIDTH.sideDefaultPercent,
  screenshotSideFrameHeightPercent: COVER_SCREENSHOT_FRAME_HEIGHT.sideDefaultPercent,
  logoLeft: '/icons/appwrite.svg',
  logoRight: '/icons/github.svg',
  icon: '/icons/appwrite.svg',
  screenshot: '',
} as const

function parseFormat(value: string | null): CoverImageFormat {
  const normalized = value?.trim().toLowerCase()
  if (normalized && (COVER_IMAGE_FORMATS as readonly string[]).includes(normalized)) {
    return normalized as CoverImageFormat
  }
  return DEFAULT_COVER_VALUES.format
}

function parseTemplate(value: string | null): CoverTemplateId {
  const normalized = value?.trim()
  if (normalized && isCoverTemplateId(normalized)) return normalized
  return DEFAULT_COVER_VALUES.template
}

function parseTheme(value: string | null): CoverThemeId {
  return resolveCoverThemeId(value?.trim().toLowerCase())
}

function parseCoverScreenshotFields(
  searchParams: URLSearchParams,
  options: {
    frameWidthPercentDefault: number
    frameHeightPercentDefault?: number
    angled?: boolean
  },
): CoverScreenshotFields {
  const frameWidthLimits = COVER_SCREENSHOT_FRAME_WIDTH
  const frameHeightLimits = COVER_SCREENSHOT_FRAME_HEIGHT

  const frameWidthPercentRaw = searchParams.get('frameWidthPercent')
  let frameWidthPercent = options.frameWidthPercentDefault
  if (frameWidthPercentRaw != null && frameWidthPercentRaw !== '') {
    frameWidthPercent = parseNumberParam(
      frameWidthPercentRaw,
      options.frameWidthPercentDefault,
      frameWidthLimits.minPercent,
      frameWidthLimits.maxPercent,
    )
  }

  let frameHeightPercent: number | undefined
  if (!options.angled) {
    const frameHeightPercentRaw = searchParams.get('frameHeightPercent')
    const defaultHeightPercent =
      options.frameHeightPercentDefault ?? COVER_SCREENSHOT_FRAME_HEIGHT.defaultPercent

    frameHeightPercent = defaultHeightPercent
    if (frameHeightPercentRaw != null && frameHeightPercentRaw !== '') {
      frameHeightPercent = parseNumberParam(
        frameHeightPercentRaw,
        defaultHeightPercent,
        frameHeightLimits.minPercent,
        frameHeightLimits.maxPercent,
      )
    }
  }

  return {
    title: options.angled
      ? undefined
      : parseCoverOptionalText(searchParams.get('title')),
    subtitle: options.angled
      ? undefined
      : searchParams.get('subtitle')?.trim() || undefined,
    screenshot: searchParams.get('screenshot')?.trim() || undefined,
    zoom: parseNumberParam(
      searchParams.get('zoom'),
      DEFAULT_COVER_VALUES.zoom,
      1,
      3,
    ),
    focusX: parseNumberParam(
      searchParams.get('focusX'),
      DEFAULT_COVER_VALUES.focusX,
      0,
      100,
    ),
    focusY: parseNumberParam(
      searchParams.get('focusY'),
      DEFAULT_COVER_VALUES.focusY,
      0,
      100,
    ),
    frameWidthPercent,
    frameHeightPercent,
  }
}

function parseCoverScreenshotAngled3DFields(
  searchParams: URLSearchParams,
  defaults: CoverScreenshotAngled3DFields = COVER_SCREENSHOT_ANGLED_3D_DEFAULTS,
): CoverScreenshotAngled3DFields {
  const limits = COVER_SCREENSHOT_ANGLED_3D_LIMITS

  return {
    rotateX: parseNumberParam(
      searchParams.get('rotateX'),
      defaults.rotateX,
      limits.rotateX.min,
      limits.rotateX.max,
    ),
    rotateZ: parseNumberParam(
      searchParams.get('rotateZ'),
      defaults.rotateZ,
      limits.rotateZ.min,
      limits.rotateZ.max,
    ),
    rotateY: parseNumberParam(
      searchParams.get('rotateY'),
      defaults.rotateY,
      limits.rotateY.min,
      limits.rotateY.max,
    ),
    translateX: parseNumberParam(
      searchParams.get('translateX'),
      defaults.translateX,
      limits.translateX.min,
      limits.translateX.max,
    ),
    translateY: parseNumberParam(
      searchParams.get('translateY'),
      defaults.translateY,
      limits.translateY.min,
      limits.translateY.max,
    ),
    displayScale: parseNumberParam(
      searchParams.get('displayScale'),
      defaults.displayScale,
      limits.displayScale.min,
      limits.displayScale.max,
    ),
    posXRatio: parseNumberParam(
      searchParams.get('posXRatio'),
      defaults.posXRatio,
      limits.posXRatio.min,
      limits.posXRatio.max,
    ),
    posYRatio: parseNumberParam(
      searchParams.get('posYRatio'),
      defaults.posYRatio,
      limits.posYRatio.min,
      limits.posYRatio.max,
    ),
  }
}

export function parseCoverRenderData(
  searchParams: URLSearchParams,
): CoverRenderData {
  const template = parseTemplate(searchParams.get('template'))
  const theme = parseTheme(searchParams.get('theme'))
  const format = parseFormat(searchParams.get('format'))
  const width = parseNumberParam(
    searchParams.get('width'),
    DEFAULT_COVER_VALUES.width,
    320,
    4096,
  )
  const height = parseNumberParam(
    searchParams.get('height'),
    DEFAULT_COVER_VALUES.height,
    200,
    4096,
  )

  const shared = {
    theme,
    format,
    width,
    height,
  }

  if (isCoverExtraTemplateId(template)) {
    return { ...shared, ...parseCoverExtraTemplateData(template, searchParams) }
  }

  switch (template) {
    case 'integration':
      return {
        ...shared,
        template,
        title: parseCoverOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        logoLeft: searchParams.get('logoLeft')?.trim() || undefined,
        logoRight: searchParams.get('logoRight')?.trim() || undefined,
        connector:
          searchParams.get('connector')?.trim() || DEFAULT_COVER_VALUES.connector,
      }
    case 'integration-icon':
      return {
        ...shared,
        template,
        icon: searchParams.get('icon')?.trim() || undefined,
        iconSize: parseNumberParam(
          searchParams.get('iconSize'),
          DEFAULT_COVER_VALUES.integrationIconSize,
          96,
          200,
        ),
      }
    case 'showcase-icon':
      return {
        ...shared,
        template,
        title: parseCoverOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        icon: searchParams.get('icon')?.trim() || undefined,
        iconSize: parseNumberParam(
          searchParams.get('iconSize'),
          DEFAULT_COVER_VALUES.iconSize,
          48,
          220,
        ),
      }
    case 'title-icon':
      return {
        ...shared,
        template,
        title: parseCoverTitle(
          searchParams.get('title'),
          DEFAULT_COVER_VALUES.titleIconTitle,
        ),
        icon:
          searchParams.get('icon')?.trim() || DEFAULT_COVER_VALUES.titleIconIcon,
        iconSize: parseNumberParam(
          searchParams.get('iconSize'),
          DEFAULT_COVER_VALUES.titleIconSize,
          40,
          128,
        ),
      }
    case 'screenshot':
    case 'screenshot-two-line':
      return {
        ...shared,
        template,
        ...parseCoverScreenshotFields(searchParams, {
          frameWidthPercentDefault: DEFAULT_COVER_VALUES.frameWidthPercent,
          frameHeightPercentDefault: DEFAULT_COVER_VALUES.frameHeightPercent,
        }),
      }
    case 'screenshot-side':
      return {
        ...shared,
        template,
        ...parseCoverScreenshotFields(searchParams, {
          frameWidthPercentDefault: DEFAULT_COVER_VALUES.screenshotSideFrameWidthPercent,
          frameHeightPercentDefault: DEFAULT_COVER_VALUES.screenshotSideFrameHeightPercent,
        }),
      }
    case 'screenshot-angled':
      return {
        ...shared,
        template,
        ...parseCoverScreenshotFields(searchParams, {
          frameWidthPercentDefault: DEFAULT_COVER_VALUES.screenshotAngledFrameWidthPercent,
          angled: true,
        }),
        ...parseCoverScreenshotAngled3DFields(searchParams),
      }
    case 'cards-angled':
      return {
        ...shared,
        template,
        columns: parseNumberParam(
          searchParams.get('columns'),
          COVER_CARDS_ANGLED_GRID.columns.default,
          COVER_CARDS_ANGLED_GRID.columns.min,
          COVER_CARDS_ANGLED_GRID.columns.max,
        ),
        rows: parseNumberParam(
          searchParams.get('rows'),
          COVER_CARDS_ANGLED_GRID.rows.default,
          COVER_CARDS_ANGLED_GRID.rows.min,
          COVER_CARDS_ANGLED_GRID.rows.max,
        ),
        iconSize: parseNumberParam(
          searchParams.get('iconSize'),
          COVER_CARDS_ANGLED_GRID.iconSize.default,
          COVER_CARDS_ANGLED_GRID.iconSize.min,
          COVER_CARDS_ANGLED_GRID.iconSize.max,
        ),
        gap: parseNumberParam(
          searchParams.get('gap'),
          COVER_CARDS_ANGLED_GRID.gap.default,
          COVER_CARDS_ANGLED_GRID.gap.min,
          COVER_CARDS_ANGLED_GRID.gap.max,
        ),
        ...Object.fromEntries(
          getCoverCardsAngledIconKeys().flatMap((key) => {
            const visibilityKey = getCoverCardsAngledIconVisibilityKey(key)
            const visibility = parseCoverCardsAngledIconVisibility(
              searchParams.get(visibilityKey),
            )

            return [
              [key, searchParams.get(key)?.trim() || undefined],
              [visibilityKey, visibility],
            ] as const
          }),
        ),
        ...parseCoverScreenshotAngled3DFields(
          searchParams,
          COVER_CARDS_ANGLED_3D_DEFAULTS,
        ),
      }
    case 'table':
      return {
        ...shared,
        template,
        title: parseCoverOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        columns: parseNumberParam(
          searchParams.get('columns'),
          COVER_TABLE_GRID.columns.default,
          COVER_TABLE_GRID.columns.min,
          COVER_TABLE_GRID.columns.max,
        ),
        rows: parseNumberParam(
          searchParams.get('rows'),
          COVER_TABLE_GRID.rows.default,
          COVER_TABLE_GRID.rows.min,
          COVER_TABLE_GRID.rows.max,
        ),
        showHeader: parseBooleanParam(searchParams.get('showHeader'), true),
        frameWidthPercent: parseNumberParam(
          searchParams.get('frameWidthPercent'),
          COVER_TABLE_DEFAULT_FRAME_WIDTH_PERCENT,
          COVER_SCREENSHOT_FRAME_WIDTH.minPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.maxPercent,
        ),
        ...Object.fromEntries(
          getCoverTableHeaderKeys().map((key) => [
            key,
            searchParams.get(key)?.trim() || undefined,
          ]),
        ),
        ...Object.fromEntries(
          Array.from({ length: COVER_TABLE_GRID.rows.max }, (_, row) =>
            Array.from({ length: COVER_TABLE_GRID.columns.max }, (_, col) => {
              const key = getCoverTableCellKey(row, col)
              return [key, searchParams.get(key)?.trim() || undefined]
            }),
          ).flat(),
        ),
      }
    case 'bar-chart':
      return {
        ...shared,
        template,
        title: parseCoverOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        frameWidthPercent: parseNumberParam(
          searchParams.get('frameWidthPercent'),
          COVER_CHART_DEFAULT_FRAME_WIDTH_PERCENT,
          COVER_SCREENSHOT_FRAME_WIDTH.minPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.maxPercent,
        ),
        pointCount: parseNumberParam(
          searchParams.get('pointCount'),
          COVER_CHART.pointCount.default,
          COVER_CHART.pointCount.min,
          COVER_CHART.pointCount.max,
        ),
        showGrid: parseBooleanParam(searchParams.get('showGrid'), true),
        showValues: parseBooleanParam(searchParams.get('showValues'), false),
        ...Object.fromEntries(
          getCoverChartLabelKeys().map((key) => [
            key,
            searchParams.get(key)?.trim() || undefined,
          ]),
        ),
        ...Object.fromEntries(
          getCoverChartValueKeys().map((key) => [
            key,
            parseNumberParam(searchParams.get(key), 0, 0, 1_000_000),
          ]),
        ),
      }
    case 'line-chart':
      return {
        ...shared,
        template,
        title: parseCoverOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        frameWidthPercent: parseNumberParam(
          searchParams.get('frameWidthPercent'),
          COVER_CHART_DEFAULT_FRAME_WIDTH_PERCENT,
          COVER_SCREENSHOT_FRAME_WIDTH.minPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.maxPercent,
        ),
        pointCount: parseNumberParam(
          searchParams.get('pointCount'),
          COVER_CHART.pointCount.default,
          COVER_CHART.pointCount.min,
          COVER_CHART.pointCount.max,
        ),
        showGrid: parseBooleanParam(searchParams.get('showGrid'), true),
        showValues: parseBooleanParam(searchParams.get('showValues'), false),
        showArea: parseBooleanParam(searchParams.get('showArea'), true),
        ...Object.fromEntries(
          getCoverChartLabelKeys().map((key) => [
            key,
            searchParams.get(key)?.trim() || undefined,
          ]),
        ),
        ...Object.fromEntries(
          getCoverChartValueKeys().map((key) => [
            key,
            parseNumberParam(searchParams.get(key), 0, 0, 1_000_000),
          ]),
        ),
      }
    case 'cli-code':
      return {
        ...shared,
        template,
        title: parseCoverOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        code: searchParams.get('code')?.trim() || DEFAULT_CLI_CODE,
        showPrompt: parseBooleanParam(searchParams.get('showPrompt'), true),
        terminalTitle:
          searchParams.get('terminalTitle')?.trim() || DEFAULT_CLI_TERMINAL_TITLE,
        terminalIcon:
          searchParams.get('terminalIcon')?.trim() || DEFAULT_CLI_TERMINAL_ICON,
        frameWidthPercent: parseNumberParam(
          searchParams.get('frameWidthPercent'),
          COVER_CLI_CODE_DEFAULT_FRAME_WIDTH_PERCENT,
          COVER_SCREENSHOT_FRAME_WIDTH.minPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.maxPercent,
        ),
      }
    case 'code-snippet':
      return {
        ...shared,
        template,
        title:
          parseCoverOptionalText(searchParams.get('title')) ?? DEFAULT_CODE_SNIPPET_TITLE,
        code: (() => {
          const raw = searchParams.get('code')
          return raw && raw.trim().length > 0 ? raw : DEFAULT_CODE_SNIPPET
        })(),
        language: parseCoverCodeSnippetLanguage(searchParams.get('language')),
        codeFontSize: parseNumberParam(
          searchParams.get('codeFontSize'),
          COVER_CODE_SNIPPET_FONT_SIZE.default,
          COVER_CODE_SNIPPET_FONT_SIZE.min,
          COVER_CODE_SNIPPET_FONT_SIZE.max,
        ),
        frameWidthPercent: parseNumberParam(
          searchParams.get('frameWidthPercent'),
          COVER_CODE_SNIPPET_DEFAULT_FRAME_WIDTH_PERCENT,
          COVER_SCREENSHOT_FRAME_WIDTH.minPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.maxPercent,
        ),
      }
    case 'milestone-split':
      return {
        ...shared,
        template,
        ...parseCoverMilestoneFields(searchParams),
      }
    case 'milestone-centered':
      return {
        ...shared,
        template,
        ...parseCoverMilestoneFields(searchParams),
      }
    case 'version-number':
      return {
        ...shared,
        template,
        ...parseCoverVersionNumberFields(searchParams),
      }
    case 'version-title':
      return {
        ...shared,
        template,
        ...parseCoverVersionTitleFields(searchParams),
      }
    case 'simple-title':
    default:
      return {
        ...shared,
        template: 'simple-title',
        title: parseCoverTitle(
          searchParams.get('title'),
          DEFAULT_COVER_VALUES.title,
        ),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        eyebrow: formatCoverEyebrow(searchParams.get('eyebrow') ?? undefined),
        cta: searchParams.get('cta')?.trim() || undefined,
      }
  }
}

export { COVER_TEMPLATE_IDS, COVER_THEMES } from '@/lib/cover-generator/constants'
