import { Query, type Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

export type DnsChoice = 'keep' | 'appwrite'
export type DnsAction = 'prepare' | 'migrate' | 'connect' | 'disconnect'
export type DnsPlan = {
  state:
    | 'external'
    | 'review'
    | 'unchanged'
    | 'applied'
    | 'manual'
    | 'active'
    | 'switch'
    | 'propagating'
  revision?: string
  servers: string[]
  observed: string[]
  rows: (Pick<
    Models.DnsRecord,
    'type' | 'name' | 'value' | 'ttl' | 'priority' | 'port' | 'weight'
  > & {
    change: 'keep' | 'add' | 'remove'
    target: 'appwrite-cdn' | 'custom'
  })[]
}

// Use the Console SDK transport until its generated methods include DNS plans.
export function postDomain<T>(
  path: string,
  params: Record<string, unknown>,
): Promise<T> {
  const { client } = sdk.forConsole.domains
  return client.call(
    'post',
    new URL(client.config.endpoint + '/domains' + path),
    { 'content-type': 'application/json' },
    params,
  )
}

export function reviewDns(
  domainId: string,
  mode: DnsAction,
  revision?: string,
  ruleId?: string,
) {
  return postDomain<DnsPlan>('/dns/plan', {
    domainId,
    mode,
    ...(revision && { revision }),
    ...(ruleId && { ruleId }),
  })
}

export async function findZone(domain: string) {
  const { domains } = await sdk.forConsole.domains.list({
    queries: [Query.equal('domain', domain)],
  })
  return domains.find((zone) => zone.domain === domain)
}

export function stageZone(teamId: string, domain: string) {
  return postDomain<Models.Domain>('', { teamId, domain, dnsOnly: true })
}
