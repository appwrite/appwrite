import { fetchConsoleAccount } from '@/lib/console-account-get'
import { sdk } from '@/lib/appwrite/sdk'

type ReceiptType = 'changelog'

const prefixFor = (type: ReceiptType, accountId: string) =>
  `console.${type}.pending:${accountId}:`

// Separate keys let two offline tabs enqueue different entries without replacing each other's reads.
export function queueReceipts(
  type: ReceiptType,
  accountId: string,
  ids: string[],
) {
  for (const id of ids)
    localStorage.setItem(prefixFor(type, accountId) + id, '1')
}

export async function syncReceipts(
  type: ReceiptType,
  accountId: string,
  refreshAccount: boolean,
): Promise<string[]> {
  const prefix = prefixFor(type, accountId)
  const pending = Object.keys(localStorage).filter((key) =>
    key.startsWith(prefix),
  )
  const batch = pending.slice(0, 100)
  if (!batch.length) {
    const account = await fetchConsoleAccount({ force: refreshAccount })
    if (account.$id !== accountId)
      throw new Error('The signed-in account changed.')
    const prefs = account.prefs
    const groups =
      prefs && 'console.receipts' in prefs
        ? prefs['console.receipts']
        : undefined
    const seen =
      groups && typeof groups === 'object'
        ? (groups as Record<string, unknown>)[type]
        : undefined
    return Array.isArray(seen)
      ? seen.filter((id): id is string => typeof id === 'string')
      : []
  }
  const { client } = sdk.forConsole
  const url = new URL(client.config.endpoint + `/account/receipts/${type}`)
  const result = (await client.call(
    'patch',
    url,
    { 'content-type': 'application/json' },
    { accountId, ids: batch.map((key) => key.slice(prefix.length)) },
  )) as { ids: string[] }
  for (const key of batch) localStorage.removeItem(key)
  return [
    ...new Set([
      ...result.ids,
      ...pending.slice(batch.length).map((key) => key.slice(prefix.length)),
    ]),
  ]
}
