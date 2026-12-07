/**
 * Native ID token sign-in is switched on separately from the browser flow.
 * These pin the pieces the drawer relies on: what reaches the server and the
 * rule that gates the switch.
 */

import { describe, expect, test } from 'bun:test'
import { ProjectOAuthProviderId } from '@appwrite.io/console'
import type { ProjectSdk } from '@/lib/appwrite/sdk'
import {
  getOAuth2NativeSignInError,
  isOAuth2ParameterRequiredWhenEnabling,
  NATIVE_CLIENT_IDS_PARAM_ID,
  supportsNativeSignIn,
} from '@/lib/oauth2/provider-field-requirements'
import {
  getOAuth2FieldType,
  parseOAuth2List,
  toggleOAuth2Choice,
  toOAuth2FieldValue,
  toOAuth2SubmitValue,
  pruneOAuth2Body,
  updateProjectOAuth2Provider,
} from '@/lib/oauth2/update-project-oauth2'
import { getOAuth2SignInStatus } from '@/lib/oauth2/sign-in-status'

const CLIENT_ID = { $id: 'clientId', name: 'Client ID' }
const NATIVE = { $id: NATIVE_CLIENT_IDS_PARAM_ID, name: 'Native client IDs' }

function fakeProjectSdk() {
  const calls: unknown[] = []
  const sdk = {
    project: {
      updateOAuth2Google: async (body: unknown) => {
        calls.push(body)
      },
    },
  }
  return { sdk: sdk as unknown as ProjectSdk, calls }
}

describe('pruneOAuth2Body', () => {
  test('keeps both switches and trims credential strings', () => {
    expect(
      pruneOAuth2Body({
        enabled: false,
        nativeEnabled: true,
        clientId: '  abc  ',
        clientSecret: '',
      }),
    ).toEqual({ enabled: false, nativeEnabled: true, clientId: 'abc' })
  })

  test('keeps an empty list, since that is how a stored list is cleared', () => {
    expect(pruneOAuth2Body({ nativeClientIds: [] })).toEqual({
      nativeClientIds: [],
    })
    expect(pruneOAuth2Body({ nativeClientIds: [' a ', '', 'b'] })).toEqual({
      nativeClientIds: ['a', 'b'],
    })
  })
})

describe('parseOAuth2List', () => {
  test('reads a single value', () => {
    expect(parseOAuth2List('select_account')).toEqual(['select_account'])
  })

  test('reads the catalog JSON example', () => {
    expect(parseOAuth2List('["select_account"]')).toEqual(['select_account'])
  })

  test('reads comma and space separated values', () => {
    expect(parseOAuth2List('login, consent')).toEqual(['login', 'consent'])
  })

  test('sends an empty list for an empty field', () => {
    expect(parseOAuth2List('')).toEqual([])
  })
})

describe('OAuth2 field types', () => {
  test('uses the type the server reports', () => {
    expect(getOAuth2FieldType({ $id: 'maxAge', type: 'integer' })).toBe('integer')
    expect(getOAuth2FieldType({ $id: 'prompt', type: 'array' })).toBe('array')
  })

  test('treats prompt as a list on servers without types', () => {
    expect(getOAuth2FieldType({ $id: 'prompt' })).toBe('array')
    expect(getOAuth2FieldType({ $id: 'clientId' })).toBe('string')
  })

  test('converts text to the accepted type', () => {
    expect(toOAuth2FieldValue('integer', '3600')).toBe(3600)
    expect(toOAuth2FieldValue('integer', '')).toBeUndefined()
    expect(toOAuth2FieldValue('boolean', 'true')).toBe(true)
    expect(toOAuth2FieldValue('array', 'login, consent')).toEqual(['login', 'consent'])
    expect(toOAuth2FieldValue('array', '')).toBeUndefined()
    expect(toOAuth2FieldValue('string', 'abc')).toBe('abc')
  })
})

describe('toggleOAuth2Choice', () => {
  const choices = ['none', 'login', 'consent', 'select_account']

  test('adds a choice in catalog order', () => {
    expect(toggleOAuth2Choice(choices, ['consent'], 'login', true)).toEqual([
      'login',
      'consent',
    ])
  })

  test('keeps none on its own', () => {
    expect(toggleOAuth2Choice(choices, ['login'], 'none', true)).toEqual(['none'])
    expect(toggleOAuth2Choice(choices, ['none'], 'login', true)).toEqual(['login'])
  })

  test('swaps the choice when only one is allowed', () => {
    expect(toggleOAuth2Choice(choices, ['login'], 'consent', true, 1)).toEqual([
      'consent',
    ])
  })

  test('clears a choice', () => {
    expect(
      toggleOAuth2Choice(choices, ['login', 'consent'], 'login', false),
    ).toEqual(['consent'])
  })
})

describe('toOAuth2SubmitValue', () => {
  const prompt = { $id: 'prompt', type: 'array' }

  test('resets the default when a stored list is cleared', () => {
    expect(toOAuth2SubmitValue('microsoft', prompt, '', 'login')).toEqual([])
  })

  test('keeps the stored Google prompt when cleared', () => {
    expect(toOAuth2SubmitValue('google', prompt, '', 'consent')).toBeUndefined()
  })

  test('sends nothing for a list that was already empty', () => {
    expect(toOAuth2SubmitValue('microsoft', prompt, '', '')).toBeUndefined()
  })

  test('sends the chosen values', () => {
    expect(
      toOAuth2SubmitValue('google', prompt, 'select_account', 'consent'),
    ).toEqual(['select_account'])
  })
})

describe('updateProjectOAuth2Provider', () => {
  test('sends the pruned body through the typed SDK method', async () => {
    const { sdk, calls } = fakeProjectSdk()
    await updateProjectOAuth2Provider(sdk, ProjectOAuthProviderId.Google, {
      enabled: true,
      clientId: 'abc',
      clientSecret: '',
    })
    expect(calls).toEqual([{ enabled: true, clientId: 'abc' }])
  })

  test('native settings travel with the rest of the body', async () => {
    const { sdk, calls } = fakeProjectSdk()
    await updateProjectOAuth2Provider(sdk, ProjectOAuthProviderId.Google, {
      enabled: false,
      nativeEnabled: true,
      nativeClientIds: ['ios.apps.googleusercontent.com'],
    })
    expect(calls).toEqual([
      {
        enabled: false,
        nativeEnabled: true,
        nativeClientIds: ['ios.apps.googleusercontent.com'],
      },
    ])
  })
})

describe('native sign-in rules', () => {
  test('support comes from the server catalog, not a provider list', () => {
    expect(supportsNativeSignIn([CLIENT_ID, NATIVE])).toBe(true)
    expect(supportsNativeSignIn([CLIENT_ID])).toBe(false)
  })

  test('the audience list is never required by the browser flow', () => {
    expect(
      isOAuth2ParameterRequiredWhenEnabling(
        'apple',
        NATIVE_CLIENT_IDS_PARAM_ID,
        false,
      ),
    ).toBe(false)
  })

  test('switching native on needs a client ID or one native client ID', () => {
    const base = { parameters: [CLIENT_ID, NATIVE], nativeEnabled: true }
    expect(
      getOAuth2NativeSignInError({
        ...base,
        nativeClientIds: [],
        formFields: {},
      }),
    ).toBeDefined()
    expect(
      getOAuth2NativeSignInError({
        ...base,
        nativeClientIds: ['com.example.app'],
        formFields: {},
      }),
    ).toBeUndefined()
    expect(
      getOAuth2NativeSignInError({
        ...base,
        nativeClientIds: [],
        formFields: { clientId: 'web-client' },
      }),
    ).toBeUndefined()
    expect(
      getOAuth2NativeSignInError({
        ...base,
        nativeClientIds: [],
        formFields: {},
        initialFields: { clientId: 'stored-client' },
      }),
    ).toBeUndefined()
  })

  test('nothing is required while native sign-in stays off', () => {
    expect(
      getOAuth2NativeSignInError({
        parameters: [CLIENT_ID, NATIVE],
        nativeEnabled: false,
        nativeClientIds: [],
        formFields: {},
      }),
    ).toBeUndefined()
  })
})

describe('getOAuth2SignInStatus', () => {
  test('names the flows that are on, so native-only never reads as disabled', () => {
    const status = (browserEnabled: boolean, nativeEnabled: boolean) =>
      getOAuth2SignInStatus({ browserEnabled, nativeEnabled })

    expect(status(false, false)).toBe('off')
    expect(status(true, false)).toBe('browser')
    expect(status(false, true)).toBe('native')
    expect(status(true, true)).toBe('browser-and-native')
  })
})
