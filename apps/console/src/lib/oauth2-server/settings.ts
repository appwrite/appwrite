import type { Models } from '@appwrite.io/console'
import {
  oauth2DurationFromSeconds,
  oauth2DurationInputToSeconds,
  type OAuth2ServerDurationInput,
} from '@/lib/oauth2-server/duration'
import {
  normalizeOAuth2UserCodeFormat,
  type OAuth2ServerUserCodeFormat,
} from '@/lib/oauth2-server/constants'
import { mergeOAuth2Scopes } from '@/lib/oauth2-server/scopes'

export type OAuth2ServerFormState = {
  enabled: boolean
  authorizationUrl: string
  scopes: string[]
  defaultScopes: string[]
  authorizationDetailsTypes: string[]
  accessToken: OAuth2ServerDurationInput
  refreshToken: OAuth2ServerDurationInput
  publicAccessToken: OAuth2ServerDurationInput
  publicRefreshToken: OAuth2ServerDurationInput
  confidentialPkce: boolean
  verificationUrl: string
  userCodeLength: number | null
  userCodeFormat: OAuth2ServerUserCodeFormat
  deviceCode: OAuth2ServerDurationInput
  installationScopes: string[]
  installationAccessToken: OAuth2ServerDurationInput
}

export type DurationFieldKey =
  | 'accessToken'
  | 'refreshToken'
  | 'publicAccessToken'
  | 'publicRefreshToken'
  | 'deviceCode'
  | 'installationAccessToken'

export type OAuth2ServerSection =
  | 'status'
  | 'integration'
  | 'tokens'
  | 'device'
  | 'installations'

/** Which form fields each card owns; a card's Update only writes these. */
const SECTION_FIELDS: Record<
  OAuth2ServerSection,
  ReadonlyArray<keyof OAuth2ServerFormState>
> = {
  status: ['enabled', 'authorizationUrl'],
  integration: ['scopes', 'defaultScopes', 'authorizationDetailsTypes'],
  tokens: [
    'accessToken',
    'refreshToken',
    'publicAccessToken',
    'publicRefreshToken',
    'confidentialPkce',
  ],
  device: ['verificationUrl', 'userCodeLength', 'userCodeFormat', 'deviceCode'],
  installations: ['installationScopes', 'installationAccessToken'],
}

/** Mirrors the `updateOAuth2Server` object parameter. */
export type OAuth2ServerUpdatePayload = {
  enabled: boolean
  authorizationUrl: string
  scopes: string[]
  authorizationDetailsTypes: string[]
  accessTokenDuration?: number
  refreshTokenDuration?: number
  publicAccessTokenDuration?: number
  publicRefreshTokenDuration?: number
  installationAccessTokenDuration?: number
  confidentialPkce: boolean
  verificationUrl?: string
  userCodeLength?: number
  userCodeFormat: string
  deviceCodeDuration?: number
  defaultScopes: string[]
  installationScopes: string[]
}

export function formStateFromProject(
  project: Models.Project,
): OAuth2ServerFormState {
  return {
    enabled: project.oAuth2ServerEnabled ?? false,
    authorizationUrl: project.oAuth2ServerAuthorizationUrl ?? '',
    scopes: mergeOAuth2Scopes(project.oAuth2ServerScopes ?? []),
    defaultScopes: project.oAuth2ServerDefaultScopes ?? [],
    authorizationDetailsTypes:
      project.oAuth2ServerAuthorizationDetailsTypes ?? [],
    accessToken: oauth2DurationFromSeconds(
      project.oAuth2ServerAccessTokenDuration ?? null,
      'hours',
    ),
    refreshToken: oauth2DurationFromSeconds(
      project.oAuth2ServerRefreshTokenDuration ?? null,
      'days',
    ),
    publicAccessToken: oauth2DurationFromSeconds(
      project.oAuth2ServerPublicAccessTokenDuration ?? null,
      'hours',
    ),
    publicRefreshToken: oauth2DurationFromSeconds(
      project.oAuth2ServerPublicRefreshTokenDuration ?? null,
      'days',
    ),
    confidentialPkce: project.oAuth2ServerConfidentialPkce ?? false,
    verificationUrl: project.oAuth2ServerVerificationUrl ?? '',
    userCodeLength: project.oAuth2ServerUserCodeLength ?? null,
    userCodeFormat: normalizeOAuth2UserCodeFormat(
      project.oAuth2ServerUserCodeFormat,
    ),
    deviceCode: oauth2DurationFromSeconds(
      project.oAuth2ServerDeviceCodeDuration ?? null,
      'minutes',
    ),
    installationScopes: project.oAuth2ServerInstallationScopes ?? [],
    installationAccessToken: oauth2DurationFromSeconds(
      project.oAuth2ServerInstallationAccessTokenDuration ?? null,
      'hours',
    ),
  }
}

export function pickSection(
  state: OAuth2ServerFormState,
  section: OAuth2ServerSection,
): Partial<OAuth2ServerFormState> {
  const picked: Record<string, unknown> = {}
  for (const field of SECTION_FIELDS[section]) {
    picked[field] = state[field]
  }
  return picked as Partial<OAuth2ServerFormState>
}

function isDurationInput(value: unknown): value is OAuth2ServerDurationInput {
  return typeof value === 'object' && value !== null && 'unit' in value
}

/** Comparable snapshot of a card's fields: durations as seconds, strings trimmed. */
export function sectionSnapshot(
  state: OAuth2ServerFormState,
  section: OAuth2ServerSection,
): string {
  const values = SECTION_FIELDS[section].map((field) => {
    const value = state[field]
    if (field === 'scopes') return mergeOAuth2Scopes(value as string[])
    if (isDurationInput(value)) return oauth2DurationInputToSeconds(value)
    if (typeof value === 'string') return value.trim()
    return value
  })
  return JSON.stringify(values)
}

/**
 * The API replaces the whole configuration on every call and resets any
 * omitted parameter to its default, so every field is always sent: the
 * saved card's values come from the form, everything else from the server.
 */
export function buildUpdatePayload(
  server: OAuth2ServerFormState,
  form: OAuth2ServerFormState,
  section: OAuth2ServerSection,
): OAuth2ServerUpdatePayload {
  const merged: OAuth2ServerFormState = {
    ...server,
    ...pickSection(form, section),
    // The authorization URL is required by the API whenever the server is
    // saved, so the form value wins for every card (see the status hint).
    authorizationUrl: form.authorizationUrl,
  }
  const scopes = mergeOAuth2Scopes(merged.scopes)
  const seconds = (input: OAuth2ServerDurationInput) =>
    oauth2DurationInputToSeconds(input) ?? undefined

  return {
    enabled: merged.enabled,
    authorizationUrl: merged.authorizationUrl.trim(),
    scopes,
    defaultScopes: merged.defaultScopes.filter((scope) =>
      scopes.includes(scope),
    ),
    authorizationDetailsTypes: merged.authorizationDetailsTypes,
    accessTokenDuration: seconds(merged.accessToken),
    refreshTokenDuration: seconds(merged.refreshToken),
    publicAccessTokenDuration: seconds(merged.publicAccessToken),
    publicRefreshTokenDuration: seconds(merged.publicRefreshToken),
    installationAccessTokenDuration: seconds(merged.installationAccessToken),
    confidentialPkce: merged.confidentialPkce,
    // Device flow is off when the URL is empty. The API rejects an empty
    // string, so leave it out and let it reset to its default.
    verificationUrl: merged.verificationUrl.trim() || undefined,
    userCodeLength: merged.userCodeLength ?? undefined,
    userCodeFormat: merged.userCodeFormat,
    deviceCodeDuration: seconds(merged.deviceCode),
    installationScopes: merged.installationScopes,
  }
}
