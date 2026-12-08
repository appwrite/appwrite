import { describe, expect, test } from 'bun:test'
import {
  getUncategorizedBillingLines,
  type BillingProjectResourceCategoryGroup,
} from '@/lib/billing/project-breakdown-resources'

describe('getUncategorizedBillingLines', () => {
  const categories: BillingProjectResourceCategoryGroup[] = [
    {
      id: 'reviews',
      label: 'Reviews',
      resources: [
        {
          resourceId: 'reviewCredits',
          name: 'Code review credits',
          usage: 2300,
          limit: 2000,
          cost: 3,
          formatType: 'number',
          category: 'reviews',
          showLimit: true,
          requiresUpgrade: false,
        },
      ],
    },
  ]

  test('leaves out lines a category already shows', () => {
    const lines = [{ resourceId: 'reviewCredits', type: 'usage', amount: 300 }]

    expect(getUncategorizedBillingLines(lines, categories)).toEqual([])
  })

  test('leaves out $0 usage lines no category shows', () => {
    const lines = [
      { resourceId: 'users', type: 'usage', amount: 0 },
      { resourceId: 'buildsStorage', type: 'usage', amount: 0 },
    ]

    expect(getUncategorizedBillingLines(lines, categories)).toEqual([])
  })

  test('keeps charged lines and non-usage lines', () => {
    const lines = [
      { resourceId: 'analyticsEvents', type: 'usage', amount: 120 },
      { resourceId: null, type: 'plan', amount: 0 },
      { resourceId: 'member', type: 'addon', amount: 1500 },
    ]

    expect(getUncategorizedBillingLines(lines, categories)).toEqual(lines)
  })
})
