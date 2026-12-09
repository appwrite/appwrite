import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  getUsageNavGroups,
  isValidUsageCategory,
  planSupportsAI,
} from '@/components/pages/projects/$projectId/usage/usage-nav'

function plan(fields: Record<string, unknown>) {
  return { $id: 'tier-1', name: 'Pro', ...fields } as Models.BillingPlan
}

function navCategoryIds(options: Parameters<typeof getUsageNavGroups>[1]) {
  return getUsageNavGroups('pro', options).flatMap((group) =>
    group.categories.map((category) => category.id),
  )
}

describe('AI usage category', () => {
  test('a plan has AI only when it reports supportsAI', () => {
    expect(planSupportsAI(plan({ supportsAI: true }))).toBe(true)
    expect(planSupportsAI(plan({ supportsAI: false }))).toBe(false)
    // Plans from a Cloud that does not send the flag yet.
    expect(planSupportsAI(plan({}))).toBe(false)
    // Not loaded yet, or the organization has no plan.
    expect(planSupportsAI(undefined)).toBe(false)
    expect(planSupportsAI(null)).toBe(false)
  })

  test('the plan label does not unlock AI', () => {
    // Scale reads as "core" in the Console's plan labels; only the flag counts.
    expect(planSupportsAI(plan({ $id: 'tier-2', name: 'Scale' }))).toBe(false)
  })

  test('the nav hides AI unless the plan has it', () => {
    expect(navCategoryIds({})).not.toContain('ai')
    expect(navCategoryIds({ ai: false })).not.toContain('ai')
    expect(navCategoryIds({ ai: planSupportsAI(plan({})) })).not.toContain('ai')
  })

  test('the nav shows AI in Products, after videos', () => {
    const products = getUsageNavGroups('pro', {
      videos: true,
      ai: planSupportsAI(plan({ supportsAI: true })),
    }).find((group) => group.id === 'products')
    const ids = products?.categories.map((category) => category.id) ?? []

    expect(ids).toContain('ai')
    expect(ids.indexOf('ai')).toBe(ids.indexOf('videos') + 1)
  })

  test('hiding AI leaves every other category in the nav', () => {
    const withAI = navCategoryIds({ videos: true, ai: true })
    const withoutAI = navCategoryIds({ videos: true, ai: false })

    expect(withoutAI).toEqual(withAI.filter((id) => id !== 'ai'))
  })

  test('ai is a category the route can open, unknown ids are not', () => {
    // The route redirects /usage/ai itself when the plan has no AI.
    expect(isValidUsageCategory('ai')).toBe(true)
    expect(isValidUsageCategory('not-a-category')).toBe(false)
  })
})
