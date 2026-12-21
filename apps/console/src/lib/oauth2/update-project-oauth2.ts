import type { Project } from '@appwrite.io/console'
import { ProjectOAuthProviderId } from '@appwrite.io/console'
import type { ProjectSdk } from '@/lib/appwrite/sdk'

/** Providers listed in the catalog enum but without a project update endpoint in this SDK. */
const OAUTH2_PROVIDER_IDS_WITHOUT_UPDATE = new Set<string>([
  ProjectOAuthProviderId.Yammer,
])

type OAuth2UpdateBody = Record<string, unknown>

/** Form values for one provider: credential strings, the two switches, and the native audience list. */
export type OAuth2UpdateValues = Record<
  string,
  string | number | boolean | string[]
>

type OAuth2UpdateHandler = (
  project: Project,
  body: OAuth2UpdateBody,
) => Promise<unknown>

/**
 * Maps each {@link ProjectOAuthProviderId} to the matching `project.updateOAuth2*` SDK method.
 */
const OAUTH2_UPDATE_BY_PROVIDER: Partial<
  Record<ProjectOAuthProviderId, OAuth2UpdateHandler>
> = {
  [ProjectOAuthProviderId.Amazon]: (p, b) => p.updateOAuth2Amazon(b),
  [ProjectOAuthProviderId.Apple]: (p, b) => p.updateOAuth2Apple(b),
  [ProjectOAuthProviderId.Appwrite]: (p, b) => p.updateOAuth2Appwrite(b),
  [ProjectOAuthProviderId.Atlassian]: (p, b) => p.updateOAuth2Atlassian(b),
  [ProjectOAuthProviderId.Auth0]: (p, b) => p.updateOAuth2Auth0(b),
  [ProjectOAuthProviderId.Authentik]: (p, b) => p.updateOAuth2Authentik(b),
  [ProjectOAuthProviderId.Autodesk]: (p, b) => p.updateOAuth2Autodesk(b),
  [ProjectOAuthProviderId.Bird]: (p, b) => p.updateOAuth2Bird(b),
  [ProjectOAuthProviderId.Bitbucket]: (p, b) => p.updateOAuth2Bitbucket(b),
  [ProjectOAuthProviderId.Bitly]: (p, b) => p.updateOAuth2Bitly(b),
  [ProjectOAuthProviderId.Box]: (p, b) => p.updateOAuth2Box(b),
  [ProjectOAuthProviderId.Clerk]: (p, b) => p.updateOAuth2Clerk(b),
  [ProjectOAuthProviderId.Cloudflare]: (p, b) => p.updateOAuth2Cloudflare(b),
  [ProjectOAuthProviderId.Dailymotion]: (p, b) => p.updateOAuth2Dailymotion(b),
  [ProjectOAuthProviderId.Discord]: (p, b) => p.updateOAuth2Discord(b),
  [ProjectOAuthProviderId.Disqus]: (p, b) => p.updateOAuth2Disqus(b),
  [ProjectOAuthProviderId.Dropbox]: (p, b) => p.updateOAuth2Dropbox(b),
  [ProjectOAuthProviderId.Etsy]: (p, b) => p.updateOAuth2Etsy(b),
  [ProjectOAuthProviderId.Facebook]: (p, b) => p.updateOAuth2Facebook(b),
  [ProjectOAuthProviderId.Figma]: (p, b) => p.updateOAuth2Figma(b),
  [ProjectOAuthProviderId.Fusionauth]: (p, b) => p.updateOAuth2FusionAuth(b),
  [ProjectOAuthProviderId.Github]: (p, b) => p.updateOAuth2GitHub(b),
  [ProjectOAuthProviderId.Gitlab]: (p, b) => p.updateOAuth2Gitlab(b),
  [ProjectOAuthProviderId.Google]: (p, b) => p.updateOAuth2Google(b),
  [ProjectOAuthProviderId.Huggingface]: (p, b) => p.updateOAuth2HuggingFace(b),
  [ProjectOAuthProviderId.Instagram]: (p, b) => p.updateOAuth2Instagram(b),
  [ProjectOAuthProviderId.Kakao]: (p, b) => p.updateOAuth2Kakao(b),
  [ProjectOAuthProviderId.Keycloak]: (p, b) => p.updateOAuth2Keycloak(b),
  [ProjectOAuthProviderId.Kick]: (p, b) => p.updateOAuth2Kick(b),
  [ProjectOAuthProviderId.Line]: (p, b) => p.updateOAuth2Line(b),
  [ProjectOAuthProviderId.Linear]: (p, b) => p.updateOAuth2Linear(b),
  [ProjectOAuthProviderId.Linkedin]: (p, b) => p.updateOAuth2Linkedin(b),
  [ProjectOAuthProviderId.Microsoft]: (p, b) => p.updateOAuth2Microsoft(b),
  [ProjectOAuthProviderId.Naver]: (p, b) => p.updateOAuth2Naver(b),
  [ProjectOAuthProviderId.Netlify]: (p, b) => p.updateOAuth2Netlify(b),
  [ProjectOAuthProviderId.Notion]: (p, b) => p.updateOAuth2Notion(b),
  [ProjectOAuthProviderId.Oidc]: (p, b) => p.updateOAuth2Oidc(b),
  [ProjectOAuthProviderId.Okta]: (p, b) => p.updateOAuth2Okta(b),
  [ProjectOAuthProviderId.Patreon]: (p, b) => p.updateOAuth2Patreon(b),
  [ProjectOAuthProviderId.Paypal]: (p, b) => p.updateOAuth2Paypal(b),
  [ProjectOAuthProviderId.PaypalSandbox]: (p, b) => p.updateOAuth2PaypalSandbox(b),
  [ProjectOAuthProviderId.Podio]: (p, b) => p.updateOAuth2Podio(b),
  [ProjectOAuthProviderId.Railway]: (p, b) => p.updateOAuth2Railway(b),
  [ProjectOAuthProviderId.Reddit]: (p, b) => p.updateOAuth2Reddit(b),
  [ProjectOAuthProviderId.Resend]: (p, b) => p.updateOAuth2Resend(b),
  [ProjectOAuthProviderId.Roblox]: (p, b) => p.updateOAuth2Roblox(b),
  [ProjectOAuthProviderId.Salesforce]: (p, b) => p.updateOAuth2Salesforce(b),
  [ProjectOAuthProviderId.Slack]: (p, b) => p.updateOAuth2Slack(b),
  [ProjectOAuthProviderId.Spotify]: (p, b) => p.updateOAuth2Spotify(b),
  [ProjectOAuthProviderId.Strava]: (p, b) => p.updateOAuth2Strava(b),
  [ProjectOAuthProviderId.Stripe]: (p, b) => p.updateOAuth2Stripe(b),
  [ProjectOAuthProviderId.Supabase]: (p, b) => p.updateOAuth2Supabase(b),
  [ProjectOAuthProviderId.Tiktok]: (p, b) => p.updateOAuth2TikTok(b),
  [ProjectOAuthProviderId.Tradeshift]: (p, b) => p.updateOAuth2Tradeshift(b),
  [ProjectOAuthProviderId.TradeshiftBox]: (p, b) =>
    p.updateOAuth2TradeshiftSandbox(b),
  [ProjectOAuthProviderId.Twitch]: (p, b) => p.updateOAuth2Twitch(b),
  [ProjectOAuthProviderId.Vercel]: (p, b) => p.updateOAuth2Vercel(b),
  [ProjectOAuthProviderId.Vipps]: (p, b) => p.updateOAuth2Vipps(b),
  [ProjectOAuthProviderId.VippsSandbox]: (p, b) =>
    p.updateOAuth2VippsSandbox(b),
  [ProjectOAuthProviderId.Vk]: (p, b) => p.updateOAuth2VK(b),
  [ProjectOAuthProviderId.Webflow]: (p, b) => p.updateOAuth2Webflow(b),
  [ProjectOAuthProviderId.Wordpress]: (p, b) => p.updateOAuth2WordPress(b),
  [ProjectOAuthProviderId.Workos]: (p, b) => p.updateOAuth2WorkOS(b),
  [ProjectOAuthProviderId.X]: (p, b) => p.updateOAuth2X(b),
  [ProjectOAuthProviderId.Yahoo]: (p, b) => p.updateOAuth2Yahoo(b),
  [ProjectOAuthProviderId.Yandex]: (p, b) => p.updateOAuth2Yandex(b),
  [ProjectOAuthProviderId.Zoho]: (p, b) => p.updateOAuth2Zoho(b),
  [ProjectOAuthProviderId.Zoom]: (p, b) => p.updateOAuth2Zoom(b),
}

export function isProjectOAuthProviderId(
  providerId: string,
): providerId is ProjectOAuthProviderId {
  return (Object.values(ProjectOAuthProviderId) as string[]).includes(
    providerId,
  )
}

export function canUpdateProjectOAuth2Provider(providerId: string): boolean {
  if (!isProjectOAuthProviderId(providerId)) return false
  if (OAUTH2_PROVIDER_IDS_WITHOUT_UPDATE.has(providerId)) return false
  return OAUTH2_UPDATE_BY_PROVIDER[providerId] != null
}

export type OAuth2FieldType = 'string' | 'integer' | 'boolean' | 'array'

/** Catalog field, with the type and allowed values newer servers report. */
export type OAuth2CatalogField = {
  $id: string
  type?: string
  values?: string[]
  max?: number
}

/**
 * The value type the update endpoint accepts for a field. Older servers send
 * no type; of their fields only `prompt` is not text.
 */
export function getOAuth2FieldType(field: OAuth2CatalogField): OAuth2FieldType {
  switch (field.type) {
    case 'string':
    case 'integer':
    case 'boolean':
    case 'array':
      return field.type
  }
  return field.$id === 'prompt' ? 'array' : 'string'
}

/**
 * Reads a list typed into one text field. Accepts the catalog's JSON example
 * as well as plain comma- or space-separated values.
 */
export function parseOAuth2List(raw: string): string[] {
  return [...raw]
    .filter((char) => !'[]"\''.includes(char))
    .join('')
    .replaceAll(',', ' ')
    .split(' ')
    .filter((value) => value !== '')
}

/**
 * Selects or clears one choice of a list field, keeping what the server
 * accepts: `none` stands alone, and a field limited to one item swaps the
 * choice instead of adding to it. Choices stay in catalog order.
 */
export function toggleOAuth2Choice(
  choices: string[],
  current: string[],
  value: string,
  checked: boolean,
  max = 0,
): string[] {
  if (!checked) return current.filter((c) => c !== value)
  if (value === 'none' || max === 1) return [value]
  return choices.filter(
    (c) => c === value || (c !== 'none' && current.includes(c)),
  )
}

/**
 * Converts a field's text to the type its endpoint accepts. Empty text gives
 * undefined, so the stored value is kept; that includes lists, because Google
 * rejects an empty prompt list. A number that does not parse is sent as typed,
 * so the server reports it.
 */
export function toOAuth2FieldValue(
  type: OAuth2FieldType,
  raw: string,
): string | number | boolean | string[] | undefined {
  if (type === 'array') {
    const list = parseOAuth2List(raw)
    return list.length > 0 ? list : undefined
  }
  if (raw === '') return undefined
  if (type === 'integer') return Number.isInteger(Number(raw)) ? Number(raw) : raw
  if (type === 'boolean') return raw === 'true'
  return raw
}

/**
 * The value the form submits for one field. Clearing a stored list sends []
 * to restore the provider default; Google has no default to restore and
 * rejects an empty list, so it keeps the stored value.
 */
export function toOAuth2SubmitValue(
  providerId: string,
  field: OAuth2CatalogField,
  raw: string,
  stored: string,
): string | number | boolean | string[] | undefined {
  const type = getOAuth2FieldType(field)
  const value = toOAuth2FieldValue(type, raw)
  if (
    value === undefined &&
    type === 'array' &&
    stored !== '' &&
    providerId !== 'google'
  ) {
    return []
  }
  return value
}

/**
 * Drop empty strings so omitted credentials are left unchanged on the server.
 * Switches always travel, and so do lists: an empty list is how a stored list
 * gets cleared.
 */
export function pruneOAuth2Body(values: OAuth2UpdateValues): OAuth2UpdateBody {
  const body: OAuth2UpdateBody = {}
  for (const [key, value] of Object.entries(values)) {
    if (typeof value === 'boolean' || typeof value === 'number') {
      body[key] = value
    } else if (Array.isArray(value)) {
      body[key] = value.map((item) => item.trim()).filter((item) => item !== '')
    } else {
      const trimmed = value.trim()
      if (trimmed !== '') body[key] = trimmed
    }
  }
  return body
}

/**
 * Updates one OAuth2 provider using the typed project SDK method for that provider.
 */
export async function updateProjectOAuth2Provider(
  projectSdk: ProjectSdk,
  providerId: string,
  values: OAuth2UpdateValues,
): Promise<void> {
  if (!isProjectOAuthProviderId(providerId)) {
    throw new Error(`Unknown OAuth2 provider "${providerId}".`)
  }

  if (OAUTH2_PROVIDER_IDS_WITHOUT_UPDATE.has(providerId)) {
    throw new Error(
      `OAuth2 provider "${providerId}" is not supported by this Appwrite server version.`,
    )
  }

  const handler = OAUTH2_UPDATE_BY_PROVIDER[providerId]
  if (!handler) {
    throw new Error(`No OAuth2 update method for provider "${providerId}".`)
  }

  await handler(projectSdk.project, pruneOAuth2Body(values))
}
