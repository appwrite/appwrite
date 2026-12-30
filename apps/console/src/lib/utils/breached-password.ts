import { getAppwriteErrorInfo } from '@/lib/utils/error-formatting'

/** True when the API refused a new password because it is in a known data breach. */
export function isBreachedPasswordError(error: unknown): boolean {
  return getAppwriteErrorInfo(error).type === 'password_pwned'
}

/**
 * True when the password was correct but the API refuses to sign in with it
 * until it is reset. The Console project only does this for breached passwords.
 */
export function isPasswordResetRequiredError(error: unknown): boolean {
  return getAppwriteErrorInfo(error).type === 'user_password_reset_required'
}
