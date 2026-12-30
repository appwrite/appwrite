import { MARKETING_SITE_ORIGIN } from '@/lib/marketing/urls'
import { getOrganizationSchema } from '@/lib/seo/organization'
import { pricingPlans } from './plans'

/**
 * Appwrite Cloud plans with a listed USD price, as schema.org offers. Start is
 * country-gated and Enterprise is quoted, so neither is included.
 */
export function getPricingSchema() {
  const url = `${MARKETING_SITE_ORIGIN}/pricing`

  return {
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'Appwrite Cloud',
    applicationCategory: 'DeveloperApplication',
    operatingSystem: 'Web',
    url,
    publisher: getOrganizationSchema(),
    offers: pricingPlans
      .filter((plan) => plan.prices?.USD !== undefined)
      .flatMap((plan) => {
        const price = String(plan.prices?.USD)
        const offer = {
          '@type': 'Offer',
          name: plan.name,
          description: plan.description,
          price,
          priceCurrency: 'USD',
          url,
          ...(plan.priceSuffix === '/month'
            ? {
                priceSpecification: {
                  '@type': 'UnitPriceSpecification',
                  price,
                  priceCurrency: 'USD',
                  unitCode: 'MON',
                  // "From" plans add usage charges on top of the listed price.
                  ...(plan.pricePrefix === 'From' ? { minPrice: price } : {}),
                },
              }
            : {}),
        }
        if (plan.annualPrices?.USD === undefined) return [offer]
        const total = String(plan.annualPrices.USD)
        return [
          offer,
          {
            ...offer,
            name: `${plan.name} (annual)`,
            price: total,
            priceSpecification: {
              '@type': 'UnitPriceSpecification',
              price: total,
              priceCurrency: 'USD',
              unitCode: 'ANN',
              ...(plan.pricePrefix === 'From' ? { minPrice: total } : {}),
            },
          },
        ]
      }),
  }
}
