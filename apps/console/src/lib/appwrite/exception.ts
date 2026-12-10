/**
 * Lightweight runtime checks for `AppwriteException` without importing the
 * monolithic `@appwrite.io/console` SDK into the root client entry chunk.
 */

export interface AppwriteExceptionLike extends Error {
  name: 'AppwriteException'
  code: number
  type: string
  response: string
}

export function isAppwriteException(
  error: unknown,
): error is AppwriteExceptionLike {
  return error instanceof Error && error.name === 'AppwriteException'
}

export function isAppwriteExceptionType(
  error: unknown,
  type: string,
): boolean {
  return isAppwriteException(error) && error.type === type
}

export function createAppwriteExceptionLike(
  message: string,
  code = 0,
  type = '',
  response = '',
): AppwriteExceptionLike {
  const err = new Error(message) as AppwriteExceptionLike
  err.name = 'AppwriteException'
  err.code = code
  err.type = type
  err.response = response
  return err
}
