import {
  COVER_SCREENSHOT_ANGLED_3D_DEFAULTS,
  COVER_SCREENSHOT_ANGLED_3D_LIMITS,
  COVER_SCREENSHOT_ANGLED_LAYOUT,
} from '@/lib/perspective-screenshot-card/constants'
import type { CoverRenderData, CoverCardsAngledIconVisibility } from '@/lib/cover-generator/types'

export type { CoverCardsAngledIconVisibility } from '@/lib/cover-generator/types'

export const COVER_CARDS_ANGLED_ICON_SLOTS = 12

export const COVER_CARDS_ANGLED_DEFAULT_ICONS = [
  '/icons/appwrite.svg',
  '/icons/github.svg',
  '/icons/vercel.svg',
  '/icons/react.svg',
  '/icons/nextjs.svg',
  '/icons/supabase.svg',
  '/icons/stripe.svg',
  '/icons/docker.svg',
  '/icons/node.svg',
  '/icons/python.svg',
  '/icons/flutter.svg',
  '/icons/figma.svg',
] as const

export const COVER_CARDS_ANGLED_GRID = {
  columns: { min: 2, max: 6, default: 4 },
  rows: { min: 2, max: 4, default: 3 },
  iconSize: { min: 48, max: 140, default: 84, step: 4 },
  gap: { min: 8, max: 48, default: 20, step: 2 },
} as const

export const COVER_CARDS_ANGLED_3D_DEFAULTS = {
  ...COVER_SCREENSHOT_ANGLED_3D_DEFAULTS,
  displayScale: 1.9,
  translateX: -65,
  translateY: -90,
  posXRatio: COVER_SCREENSHOT_ANGLED_LAYOUT.offsetXRatio,
  posYRatio: COVER_SCREENSHOT_ANGLED_LAYOUT.offsetYRatio,
} as const

export { COVER_SCREENSHOT_ANGLED_3D_LIMITS as COVER_CARDS_ANGLED_3D_LIMITS }

export const COVER_CARDS_ANGLED_ICON_KEYS = [
  'icon1',
  'icon2',
  'icon3',
  'icon4',
  'icon5',
  'icon6',
  'icon7',
  'icon8',
  'icon9',
  'icon10',
  'icon11',
  'icon12',
] as const

export type CoverCardsAngledIconKey = (typeof COVER_CARDS_ANGLED_ICON_KEYS)[number]

export type CoverCardsAngledIconVisibilityKey = `${CoverCardsAngledIconKey}Visibility`

export function getCoverCardsAngledIconVisibilityKey(
  iconKey: CoverCardsAngledIconKey,
): CoverCardsAngledIconVisibilityKey {
  return `${iconKey}Visibility`
}

export function getCoverCardsAngledIconVisibilityKeys(): CoverCardsAngledIconVisibilityKey[] {
  return getCoverCardsAngledIconKeys().map(getCoverCardsAngledIconVisibilityKey)
}

export function parseCoverCardsAngledIconVisibility(
  value: unknown,
): CoverCardsAngledIconVisibility {
  if (value === 'hidden' || value === 'fade') return value
  return 'visible'
}

export function getCoverCardsAngledIconKeys(): CoverCardsAngledIconKey[] {
  return [...COVER_CARDS_ANGLED_ICON_KEYS]
}

export function buildCoverCardsAngledDefaultIconParams(): Record<
  CoverCardsAngledIconKey,
  string
> {
  return Object.fromEntries(
    getCoverCardsAngledIconKeys().map((key, index) => [
      key,
      COVER_CARDS_ANGLED_DEFAULT_ICONS[index] ?? '/icons/appwrite.svg',
    ]),
  ) as Record<CoverCardsAngledIconKey, string>
}

export function normalizeCoverCardsAngledData(
  data: CoverRenderData,
): Extract<CoverRenderData, { template: 'cards-angled' }> {
  const cardsData = data.template === 'cards-angled' ? data : null
  const defaultIcons = buildCoverCardsAngledDefaultIconParams()
  const iconFields = Object.fromEntries(
    getCoverCardsAngledIconKeys().map((key) => [
      key,
      cardsData?.[key]?.trim() || defaultIcons[key],
    ]),
  ) as Record<CoverCardsAngledIconKey, string>

  const iconVisibilityFields = Object.fromEntries(
    getCoverCardsAngledIconKeys().map((key) => {
      const visibilityKey = getCoverCardsAngledIconVisibilityKey(key)
      return [
        visibilityKey,
        parseCoverCardsAngledIconVisibility(cardsData?.[visibilityKey]),
      ]
    }),
  ) as Record<CoverCardsAngledIconVisibilityKey, CoverCardsAngledIconVisibility>

  return {
    theme: data.theme,
    format: data.format,
    width: data.width,
    height: data.height,
    template: 'cards-angled',
    columns:
      cardsData && Number.isFinite(cardsData.columns)
        ? cardsData.columns
        : COVER_CARDS_ANGLED_GRID.columns.default,
    rows:
      cardsData && Number.isFinite(cardsData.rows)
        ? cardsData.rows
        : COVER_CARDS_ANGLED_GRID.rows.default,
    iconSize:
      cardsData && Number.isFinite(cardsData.iconSize)
        ? cardsData.iconSize
        : COVER_CARDS_ANGLED_GRID.iconSize.default,
    gap:
      cardsData && Number.isFinite(cardsData.gap)
        ? cardsData.gap
        : COVER_CARDS_ANGLED_GRID.gap.default,
    rotateX:
      cardsData && Number.isFinite(cardsData.rotateX)
        ? cardsData.rotateX
        : COVER_CARDS_ANGLED_3D_DEFAULTS.rotateX,
    rotateZ:
      cardsData && Number.isFinite(cardsData.rotateZ)
        ? cardsData.rotateZ
        : COVER_CARDS_ANGLED_3D_DEFAULTS.rotateZ,
    rotateY:
      cardsData && Number.isFinite(cardsData.rotateY)
        ? cardsData.rotateY
        : COVER_CARDS_ANGLED_3D_DEFAULTS.rotateY,
    translateX:
      cardsData && Number.isFinite(cardsData.translateX)
        ? cardsData.translateX
        : COVER_CARDS_ANGLED_3D_DEFAULTS.translateX,
    translateY:
      cardsData && Number.isFinite(cardsData.translateY)
        ? cardsData.translateY
        : COVER_CARDS_ANGLED_3D_DEFAULTS.translateY,
    displayScale:
      cardsData && Number.isFinite(cardsData.displayScale)
        ? cardsData.displayScale
        : COVER_CARDS_ANGLED_3D_DEFAULTS.displayScale,
    posXRatio:
      cardsData && Number.isFinite(cardsData.posXRatio)
        ? cardsData.posXRatio
        : COVER_CARDS_ANGLED_3D_DEFAULTS.posXRatio,
    posYRatio:
      cardsData && Number.isFinite(cardsData.posYRatio)
        ? cardsData.posYRatio
        : COVER_CARDS_ANGLED_3D_DEFAULTS.posYRatio,
    ...iconFields,
    ...iconVisibilityFields,
  }
}

export function getCoverCardsAngledIcons(
  data: Extract<CoverRenderData, { template: 'cards-angled' }>,
): string[] {
  const normalized = normalizeCoverCardsAngledData(data)
  const slotCount = Math.min(
    normalized.columns * normalized.rows,
    COVER_CARDS_ANGLED_ICON_SLOTS,
  )

  return getCoverCardsAngledIconKeys()
    .slice(0, slotCount)
    .map((key, index) => {
      const value = normalized[key]?.trim()
      return value || COVER_CARDS_ANGLED_DEFAULT_ICONS[index] || '/icons/appwrite.svg'
    })
}
