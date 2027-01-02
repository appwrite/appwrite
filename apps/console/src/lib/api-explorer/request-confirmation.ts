import type { ApiExplorerMethod } from './types'
import { translate } from '@/lib/i18n/translate'

export type SendRequestConfirmationCopy = {
  title: string
  description: string
  confirmVariant: 'default' | 'destructive'
}

export function methodRequiresSendConfirmation(
  method: ApiExplorerMethod,
): boolean {
  const httpMethod = method.httpMethod.toLowerCase()
  if (
    httpMethod === 'delete' ||
    httpMethod === 'put' ||
    httpMethod === 'patch'
  ) {
    return true
  }

  if (httpMethod !== 'post') return false

  const operationId = method.operationId.toLowerCase()
  const summary = method.summary.trim().toLowerCase()
  return (
    operationId.includes('update') ||
    summary.startsWith('update ')
  )
}

export function getSendRequestConfirmationCopy(
  method: ApiExplorerMethod,
): SendRequestConfirmationCopy {
  const httpMethod = method.httpMethod.toLowerCase()

  if (httpMethod === 'delete') {
    return {
      title: 'Send delete request',
      description: translate(
        'This will call the live API for "{summary}" and may permanently delete data. This action cannot be undone.',
      ).replace('{summary}', method.summary),
      confirmVariant: 'destructive',
    }
  }

  return {
    title: 'Send update request',
    description: translate(
      'This will call the live API for "{summary}" and may modify data in your project.',
    ).replace('{summary}', method.summary),
    confirmVariant: 'default',
  }
}
