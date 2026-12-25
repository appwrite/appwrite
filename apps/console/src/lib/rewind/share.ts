import { Client, ID, Permission, Role, Storage } from '@appwrite.io/console'
import type { RewindCard } from './card'

const STORAGE_KEY = 'rewind-2026-share'
const FILE_ID = /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,35}$/

type EnvRecord = Record<string, string | undefined>

/** The project and public bucket shared cards live in. */
function getCardStorage() {
  const env = (import.meta.env ?? process.env) as EnvRecord
  return {
    endpoint:
      env.VITE_REWIND_CARD_STORAGE_ENDPOINT ||
      'https://fra.cloud.appwrite.io/v1',
    projectId: env.VITE_REWIND_CARD_STORAGE_PROJECT_ID || 'appwrite-rewind',
    bucketId: env.VITE_REWIND_CARD_STORAGE_BUCKET_ID || 'cards',
  }
}

export const isRewindCardId = (cardId: string) => FILE_ID.test(cardId)

export function getSharedCardFileUrl(cardId: string): string {
  const { endpoint, projectId, bucketId } = getCardStorage()
  return `${endpoint}/storage/buckets/${encodeURIComponent(bucketId)}/files/${encodeURIComponent(cardId)}/view?project=${encodeURIComponent(projectId)}`
}

/** The last card they shared, so posting it twice uses the same link. */
function readShared(signature: string): string | null {
  try {
    const shared = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null')
    return shared?.signature === signature ? shared.cardId : null
  } catch {
    return null
  }
}

/** Uploads the card and returns the page that shows it on social media. */
export async function createShareUrl(
  card: RewindCard,
  image: () => Promise<Blob>,
): Promise<string> {
  const signature = JSON.stringify(card)
  let cardId = readShared(signature)
  if (!cardId) {
    const { endpoint, projectId, bucketId } = getCardStorage()
    // Uploads go to the Rewind project, never through their Console session.
    const client = new Client().setEndpoint(endpoint).setProject(projectId)
    const file = await new Storage(client).createFile({
      bucketId,
      fileId: ID.unique(),
      file: new File([await image()], 'rewind-2026.png', { type: 'image/png' }),
      permissions: [Permission.read(Role.any())],
    })
    cardId = file.$id
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ signature, cardId }))
    } catch {
      // Without storage the next share uploads the card again.
    }
  }
  return `${window.location.origin}/rewind/${cardId}`
}

export type RewindNetwork = 'x' | 'linkedin'

/** Mentions us and lets us find the posts. */
const TAGS = '@Appwrite #AppwriteRewind2026'

/** Opens a post with the line, our tags and the link, a blank line between each. */
export const getPostUrl = (
  network: RewindNetwork,
  { url, text }: { url: string; text: string },
) => {
  const post = encodeURIComponent(`${text}\n\n${TAGS}\n\n${url}`)
  return network === 'x'
    ? `https://twitter.com/intent/tweet?text=${post}`
    : `https://www.linkedin.com/feed/?shareActive=true&text=${post}`
}
