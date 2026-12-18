/**
 * An image of a text generation's message, taken from Storage. The API takes
 * an image as an HTTPS URL the provider can fetch or as a `data:` URL. A file
 * in Storage has no public URL without a file token, so the Console reads it
 * and sends it in a `data:` URL.
 */

import { withAdminMode } from '@/lib/appwrite/admin-resource-url'
import { sdk } from '@/lib/appwrite/sdk'
import { translate } from '@/lib/i18n/translate'

/** The image formats a message takes, as the API's docs name them. */
export const MESSAGE_IMAGE_ACCEPT = [
  'image/png',
  'image/jpeg',
  'image/webp',
  'image/gif',
] as const

/** The most an image in a `data:` URL can weigh. */
export const MESSAGE_IMAGE_MAX_BYTES = 5 * 1024 * 1024

/** Reads a file, such as one picked on the device, as a `data:` URL. */
export function readBlobAsDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () =>
      reject(
        reader.error ?? new Error(translate('The image could not be read.')),
      )
    reader.readAsDataURL(blob)
  })
}

/** Reads a Storage file with the Console's session, as a `data:` URL of its own MIME type. */
export async function readStorageImageAsDataUrl(
  projectId: string,
  image: { bucketId: string; fileId: string; mimeType: string },
): Promise<string> {
  const url = withAdminMode(
    sdk.forProject(projectId).storage.getFileDownload({
      bucketId: image.bucketId,
      fileId: image.fileId,
    }),
  )
  const response = await fetch(url, { credentials: 'include' })
  if (!response.ok) {
    throw new Error(
      translate(
        'The image could not be read from Storage (HTTP {status}).',
      ).replace('{status}', String(response.status)),
    )
  }
  const bytes = await response.arrayBuffer()
  return await readBlobAsDataUrl(new Blob([bytes], { type: image.mimeType }))
}
