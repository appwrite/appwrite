import { describe, expect, test } from 'bun:test'
import { AIRegion } from '@appwrite.io/console'
import {
  AI_REGIONS,
  DEFAULT_AI_DATA_POLICY,
  AI_LIST_TOTAL_LIMIT,
  formatAIListTotal,
  getAIDataPolicyViolation,
  getAIRegionLabel,
  getAIProviderTypeInfo,
  isModelAllowed,
  joinModel,
  splitModel,
  type AIDataTerms,
} from '@/lib/ai/providers'
import {
  AI_TABS,
  canAccessAITab,
  canSeeProjectNavItem,
  getFirstAllowedAIPath,
} from '@/lib/console-access-checks'
import { deriveAccessFromRolesScopes } from '@/lib/console-roles'

function policy(
  fields: Partial<typeof DEFAULT_AI_DATA_POLICY> = {},
): typeof DEFAULT_AI_DATA_POLICY {
  return { ...DEFAULT_AI_DATA_POLICY, ...fields }
}

/** Terms of a model that keeps nothing, never trains and runs in the EU. */
function terms(fields: Partial<AIDataTerms> = {}): AIDataTerms {
  return { retention: false, training: false, region: AIRegion.Eu, ...fields }
}

describe('getAIDataPolicyViolation', () => {
  test('the default policy allows every model', () => {
    expect(DEFAULT_AI_DATA_POLICY).toEqual({
      retention: true,
      regions: [],
      training: true,
    })
    for (const region of AI_REGIONS) {
      expect(
        getAIDataPolicyViolation(
          DEFAULT_AI_DATA_POLICY,
          terms({ retention: true, training: true, region: region.id }),
        ),
      ).toBeNull()
    }
  })

  test('the default policy allows a model that declares no region', () => {
    expect(
      getAIDataPolicyViolation(
        DEFAULT_AI_DATA_POLICY,
        terms({ retention: true, training: true, region: null }),
      ),
    ).toBeNull()
    expect(
      getAIDataPolicyViolation(DEFAULT_AI_DATA_POLICY, {
        retention: true,
        training: true,
      }),
    ).toBeNull()
  })

  test('a list of regions allows only models that run in one of them', () => {
    const regions = [AIRegion.Eu, AIRegion.Uk]
    expect(
      getAIDataPolicyViolation(
        policy({ regions }),
        terms({ region: AIRegion.Eu }),
      ),
    ).toBeNull()
    expect(
      getAIDataPolicyViolation(
        policy({ regions }),
        terms({ region: AIRegion.Uk }),
      ),
    ).toBeNull()
    expect(
      getAIDataPolicyViolation(
        policy({ regions }),
        terms({ region: AIRegion.Us }),
      ),
    ).toBe('region')
  })

  test('a list of regions blocks a model that declares no region', () => {
    expect(
      getAIDataPolicyViolation(
        policy({ regions: [AIRegion.Eu] }),
        terms({ region: null }),
      ),
    ).toBe('region')
    expect(
      getAIDataPolicyViolation(policy({ regions: [AIRegion.Eu] }), {
        retention: false,
        training: false,
      }),
    ).toBe('region')
  })

  test('every region listed still blocks a model that declares none', () => {
    const regions = AI_REGIONS.map((region) => region.id)
    expect(
      getAIDataPolicyViolation(
        policy({ regions }),
        terms({ region: AIRegion.Jp }),
      ),
    ).toBeNull()
    expect(
      getAIDataPolicyViolation(policy({ regions }), terms({ region: null })),
    ).toBe('region')
  })

  test('retention off blocks models that may keep data', () => {
    expect(
      getAIDataPolicyViolation(
        policy({ retention: false }),
        terms({ retention: true }),
      ),
    ).toBe('retention')
    expect(
      getAIDataPolicyViolation(policy({ retention: false }), terms()),
    ).toBeNull()
  })

  test('training off blocks models that may train', () => {
    expect(
      getAIDataPolicyViolation(
        policy({ training: false }),
        terms({ training: true }),
      ),
    ).toBe('training')
    expect(
      getAIDataPolicyViolation(policy({ training: false }), terms()),
    ).toBeNull()
  })

  test('reports the first broken rule: retention, then region, then training', () => {
    const strict = policy({
      retention: false,
      regions: [AIRegion.Eu],
      training: false,
    })
    expect(
      getAIDataPolicyViolation(
        strict,
        terms({ retention: true, training: true, region: AIRegion.Us }),
      ),
    ).toBe('retention')
    expect(
      getAIDataPolicyViolation(
        strict,
        terms({ retention: false, training: true, region: AIRegion.Us }),
      ),
    ).toBe('region')
    expect(
      getAIDataPolicyViolation(
        strict,
        terms({ retention: false, training: true, region: AIRegion.Eu }),
      ),
    ).toBe('training')
    expect(getAIDataPolicyViolation(strict, terms())).toBeNull()
  })
})

describe('isModelAllowed', () => {
  test('an empty list allows every model', () => {
    expect(isModelAllowed([], 'gpt-5.2')).toBe(true)
    expect(isModelAllowed([], '')).toBe(true)
  })

  test('an entry without a wildcard matches exactly', () => {
    expect(isModelAllowed(['gpt-5.2'], 'gpt-5.2')).toBe(true)
    expect(isModelAllowed(['gpt-5.2'], 'gpt-5.2-mini')).toBe(false)
    expect(isModelAllowed(['gpt-5.2'], 'my-gpt-5.2')).toBe(false)
    expect(isModelAllowed(['o3', 'gpt-5.2'], 'gpt-5.2')).toBe(true)
    expect(isModelAllowed(['o3', 'gpt-5.2'], 'o4')).toBe(false)
  })

  test('"*" stands for any characters, none included', () => {
    expect(isModelAllowed(['gpt-*'], 'gpt-5.2')).toBe(true)
    expect(isModelAllowed(['gpt-*'], 'gpt-')).toBe(true)
    expect(isModelAllowed(['gpt-*'], 'o3')).toBe(false)
    expect(isModelAllowed(['*-mini'], 'gpt-5.2-mini')).toBe(true)
    expect(isModelAllowed(['*-mini'], 'gpt-5.2-mini-high')).toBe(false)
    expect(isModelAllowed(['claude-*-5'], 'claude-sonnet-5')).toBe(true)
    expect(isModelAllowed(['claude-*-5'], 'claude-sonnet-4')).toBe(false)
    expect(isModelAllowed(['*'], 'anything/at-all')).toBe(true)
    expect(isModelAllowed(['o3', 'gpt-*'], 'gpt-5.2')).toBe(true)
  })

  test('a pattern covers model names with slashes of their own', () => {
    expect(isModelAllowed(['anthropic/*'], 'anthropic/claude-sonnet-5.5')).toBe(
      true,
    )
    expect(isModelAllowed(['anthropic/*'], 'openai/gpt-5.2')).toBe(false)
    expect(isModelAllowed(['*/claude-*'], 'anthropic/claude-sonnet-5.5')).toBe(
      true,
    )
  })

  test('regex characters in a name are literal', () => {
    // "." is a dot, not any character.
    expect(isModelAllowed(['gpt-5.*'], 'gpt-5.2')).toBe(true)
    expect(isModelAllowed(['gpt-5.*'], 'gpt-50')).toBe(false)
    expect(isModelAllowed(['gpt-5.2*'], 'gpt-5x2')).toBe(false)
    // "+", "?", brackets and friends match themselves only.
    expect(isModelAllowed(['llama+*'], 'llama+70b')).toBe(true)
    expect(isModelAllowed(['llama+*'], 'llamaaa70b')).toBe(false)
    expect(isModelAllowed(['model(v1)*'], 'model(v1)-a')).toBe(true)
    expect(isModelAllowed(['model(v1)*'], 'modelv1-a')).toBe(false)
    expect(isModelAllowed(['[abc]*'], '[abc]-1')).toBe(true)
    expect(isModelAllowed(['[abc]*'], 'a-1')).toBe(false)
    expect(isModelAllowed(['gpt?*'], 'gpt?5')).toBe(true)
    expect(isModelAllowed(['gpt?*'], 'gp5')).toBe(false)
    expect(isModelAllowed(['a|b*'], 'a|b1')).toBe(true)
    expect(isModelAllowed(['a|b*'], 'a')).toBe(false)
    expect(isModelAllowed(['^gpt$*'], '^gpt$-1')).toBe(true)
    expect(isModelAllowed(['^gpt$*'], 'gpt')).toBe(false)
  })

  test('a pattern matches the whole name, not a part of it', () => {
    expect(isModelAllowed(['gpt-*'], 'my-gpt-5.2')).toBe(false)
    expect(isModelAllowed(['*gpt'], 'gpt-5.2')).toBe(false)
  })
})

describe('splitModel and joinModel', () => {
  test('splits a model at the first slash', () => {
    expect(splitModel('appwrite/gpt-5.2')).toEqual({
      providerId: 'appwrite',
      modelId: 'gpt-5.2',
    })
  })

  test('keeps the slashes of an OpenRouter model in the model ID', () => {
    expect(splitModel('openrouter/anthropic/claude-sonnet-5.5')).toEqual({
      providerId: 'openrouter',
      modelId: 'anthropic/claude-sonnet-5.5',
    })
    expect(splitModel('my-router/meta/llama/3.3:free')).toEqual({
      providerId: 'my-router',
      modelId: 'meta/llama/3.3:free',
    })
  })

  test('reads a name without a slash as a provider ID', () => {
    expect(splitModel('appwrite')).toEqual({
      providerId: 'appwrite',
      modelId: '',
    })
    expect(splitModel('')).toEqual({ providerId: '', modelId: '' })
    expect(splitModel('appwrite/')).toEqual({
      providerId: 'appwrite',
      modelId: '',
    })
  })

  test('joins a provider ID and a model ID', () => {
    expect(joinModel('appwrite', 'gpt-5.2')).toBe('appwrite/gpt-5.2')
    expect(joinModel('openrouter', 'anthropic/claude-sonnet-5.5')).toBe(
      'openrouter/anthropic/claude-sonnet-5.5',
    )
  })

  test('a model survives a split and a join', () => {
    for (const model of [
      'appwrite/gpt-5.2',
      'openrouter/anthropic/claude-sonnet-5.5',
      'custom_1/llama3.3-70b-instruct',
    ]) {
      const { providerId, modelId } = splitModel(model)
      expect(joinModel(providerId, modelId)).toBe(model)
    }
  })
})

describe('formatAIListTotal', () => {
  test('shows a total under the limit as it is', () => {
    expect(formatAIListTotal(0)).toBe('0')
    expect(formatAIListTotal(42)).toBe('42')
    expect(formatAIListTotal(4999)).toBe((4999).toLocaleString())
  })

  test('shows "5000+" once the server stops counting', () => {
    expect(AI_LIST_TOTAL_LIMIT).toBe(5000)
    expect(formatAIListTotal(5000)).toBe('5000+')
    expect(formatAIListTotal(5001)).toBe('5000+')
    expect(formatAIListTotal(120000)).toBe('5000+')
  })
})

describe('labels', () => {
  test('names a region, and falls back to its code', () => {
    expect(getAIRegionLabel('eu')).toBe('European Union')
    expect(getAIRegionLabel('xx')).toBe('xx')
    expect(getAIRegionLabel(null)).toBe('')
    expect(getAIRegionLabel(undefined)).toBe('')
  })

  test('treats an unknown provider type as custom', () => {
    expect(getAIProviderTypeInfo('openrouter').name).toBe('OpenRouter')
    expect(getAIProviderTypeInfo('something-new').name).toBe('Custom')
    expect(getAIProviderTypeInfo(null).name).toBe('Custom')
  })
})

describe('AI sidebar item', () => {
  const visible = (scopes: string[]) =>
    canSeeProjectNavItem(
      deriveAccessFromRolesScopes([], scopes),
      { orgRoles: true },
      'ai',
    )

  test('shows to a member who can read any AI tab', () => {
    expect(visible(['ai.generations.read'])).toBe(true)
    expect(visible(['ai.providers.read'])).toBe(true)
    expect(visible(['ai.guardrails.read'])).toBe(true)
    expect(visible(['project.policies.read'])).toBe(true)
    expect(visible(['files.read'])).toBe(false)
  })
})

describe('AI tabs', () => {
  const ALL_AI_SCOPES = [
    'ai.generations.read',
    'ai.providers.read',
    'ai.guardrails.read',
    'project.policies.read',
  ]
  const openTabs = (scopes: string[], orgRoles = true) =>
    AI_TABS.filter((tab) =>
      canAccessAITab(
        deriveAccessFromRolesScopes([], scopes),
        { orgRoles },
        tab,
      ),
    )
  const firstPath = (scopes: string[]) =>
    getFirstAllowedAIPath(deriveAccessFromRolesScopes([], scopes), {
      orgRoles: true,
    })

  test('each tab that reads something needs its read scope', () => {
    expect(openTabs(ALL_AI_SCOPES)).toEqual([...AI_TABS])
    expect(openTabs(['ai.providers.read'])).toEqual(['providers', 'router'])
    expect(openTabs(['ai.guardrails.read'])).toEqual(['guardrails', 'router'])
    expect(openTabs(['project.policies.read'])).toEqual([
      'router',
      'data-policy',
    ])
  })

  test('without organization roles every tab opens', () => {
    expect(openTabs([], false)).toEqual([...AI_TABS])
  })

  test('a member without the generations scope starts on the first tab they can open', () => {
    expect(firstPath(ALL_AI_SCOPES)).toBe('/projects/$projectId/ai')
    expect(firstPath(['ai.providers.read'])).toBe(
      '/projects/$projectId/ai/providers',
    )
    expect(firstPath(['ai.guardrails.read'])).toBe(
      '/projects/$projectId/ai/guardrails',
    )
    expect(firstPath([])).toBe('/projects/$projectId/ai/router')
  })
})
