/**
 * Custom webhook secrets shorter than this get a warning in the Console. The API still
 * accepts 8 characters and up; 32 random characters give HMAC its full strength.
 */
export const RECOMMENDED_WEBHOOK_SECRET_LENGTH = 32

/**
 * Whether a typed custom secret is shorter than recommended. Measured after trimming, as the
 * Console sends it; empty or whitespace-only means auto-generate.
 */
export function isShortWebhookSecret(secret: string): boolean {
  const length = secret.trim().length
  return length > 0 && length < RECOMMENDED_WEBHOOK_SECRET_LENGTH
}
