import type { ProductId, ProductPageContent } from '@/lib/products/types'

/**
 * Loads a single product's page content dynamically so `/products/$productId`
 * does not bundle copy for all 14 products into one shared route chunk.
 */
export async function loadProductContent(
  id: ProductId,
): Promise<ProductPageContent> {
  switch (id) {
    case 'auth':
      return (await import('./auth')).authProductContent
    case 'databases':
      return (await import('./databases')).databasesProductContent
    case 'postgres':
      return (await import('./postgres')).postgresProductContent
    case 'storage':
      return (await import('./storage')).storageProductContent
    case 'functions':
      return (await import('./functions')).functionsProductContent
    case 'messaging':
      return (await import('./messaging')).messagingProductContent
    case 'videos':
      return (await import('./videos')).videosProductContent
    case 'realtime':
      return (await import('./realtime')).realtimeProductContent
    case 'sites':
      return (await import('./sites')).sitesProductContent
    case 'analytics':
      return (await import('./analytics')).analyticsProductContent
    case 'monitors':
      return (await import('./monitors')).monitorsProductContent
    case 'beep':
      return (await import('./beep')).beepProductContent
    case 'firewall':
      return (await import('./firewall')).firewallProductContent
    case 'reviews':
      return (await import('./reviews')).reviewsProductContent
  }
}
