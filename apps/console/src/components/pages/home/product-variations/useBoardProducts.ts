import { useMemo } from 'react'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { useI18n } from '@/lib/i18n'
import { isProductReleased } from '@/lib/products/availability'
import {
  getMarketingProductMenuCategories,
  PRODUCT_NAV_REGISTRY,
  type ProductNavCategory,
} from '@/lib/products/registry'
import { PRODUCT_THEMES, type ProductTheme } from '@/lib/products/theme'
import type { ProductIcon, ProductNavItemId } from '@/lib/products/types'

type Catalog = ReturnType<typeof useI18n>['catalog']
type HomeCopy = Catalog['website']['home']
type CategoriesCopy = Catalog['website']['products']['navigation']['categories']

/** The products the designs draw. The products menu decides their order. */
const BOARD_PRODUCT_IDS = [
  'analytics',
  'auth',
  'databases',
  'domains',
  'firewall',
  'functions',
  'messaging',
  'monitors',
  'realtime',
  'reviews',
  'sites',
  'storage',
  'videos',
] as const satisfies readonly ProductNavItemId[]

export type BoardProductId = (typeof BOARD_PRODUCT_IDS)[number]

export type BoardCategoryId = 'build' | 'deploy' | 'observe' | 'protect'

export type BoardProduct = {
  id: BoardProductId
  title: string
  description: string
  categoryId: BoardCategoryId
  icon: ProductIcon
  href: string
  tone: Pick<ProductTheme, 'tone' | 'secondaryTone'>
}

export type BoardCategory = {
  id: BoardCategoryId
  label: string
  products: BoardProduct[]
}

/** Domains is on the board without a product page, so it has no theme of its own. */
const FALLBACK_TONE = { tone: 'mint', secondaryTone: 'purple' } as const

/** On the board, the products that watch a project sit apart from the ones that guard it. */
const OBSERVE_PRODUCT_IDS: readonly ProductNavItemId[] = ['analytics', 'monitors']

function isBoardProduct(id: ProductNavItemId): id is BoardProductId {
  return BOARD_PRODUCT_IDS.some((boardId) => boardId === id)
}

function getProductCopy(homeCopy: HomeCopy, id: BoardProductId) {
  const copy = { ...homeCopy.productBento, ...homeCopy.productBoard } as Record<
    string,
    string
  >
  return {
    title: copy[`${id}Title`] ?? PRODUCT_NAV_REGISTRY[id].name,
    description: copy[`${id}Description`] ?? PRODUCT_NAV_REGISTRY[id].tagline,
  }
}

type CategoryProducts = {
  id: BoardCategoryId
  label: string
  productIds: readonly ProductNavItemId[]
}

/** The products menu's categories, with its protect category split into observe and protect. */
function getBoardCategories(
  categories: ProductNavCategory[],
  copy: CategoriesCopy,
): CategoryProducts[] {
  return categories.flatMap((category): CategoryProducts[] => {
    const { productIds } = category
    if (category.id === 'build') return [{ id: 'build', label: copy.build, productIds }]
    if (category.id === 'deploy') return [{ id: 'deploy', label: copy.deploy, productIds }]
    return [
      {
        id: 'observe',
        label: copy.observe,
        productIds: productIds.filter((id) => OBSERVE_PRODUCT_IDS.includes(id)),
      },
      {
        id: 'protect',
        label: copy.protect,
        productIds: productIds.filter((id) => !OBSERVE_PRODUCT_IDS.includes(id)),
      },
    ]
  })
}

/** The homepage products by category, in the products menu's order. */
export function useBoardProducts() {
  const { catalog } = useI18n()
  const homeCopy = catalog.website.home
  const categoriesCopy = catalog.website.products.navigation.categories

  const categories = useMemo(() => {
    const features = getActiveProfileFeatures()
    return getBoardCategories(
      getMarketingProductMenuCategories({
        agent: features.agent,
        analytics: features.analytics,
      }),
      categoriesCopy,
    )
      .map(
        (category): BoardCategory => ({
          id: category.id,
          label: category.label,
          products: category.productIds
            .filter(isBoardProduct)
            .filter((id) => isProductReleased(id, features))
            .map((id) => ({
              id,
              ...getProductCopy(homeCopy, id),
              categoryId: category.id,
              icon: PRODUCT_NAV_REGISTRY[id].icon,
              href: PRODUCT_NAV_REGISTRY[id].href,
              tone: id === 'domains' ? FALLBACK_TONE : PRODUCT_THEMES[id],
            })),
        }),
      )
      .filter((category) => category.products.length > 0)
  }, [homeCopy, categoriesCopy])

  const products = useMemo(
    () => categories.flatMap((category) => category.products),
    [categories],
  )

  return { categories, products, copy: homeCopy.productBoard }
}
