import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  getDelegationState,
  isDelegationSettling,
  isProviderForwarding,
} from '../../src/lib/domains/delegation'

const domain = (transferStatus: string, delegation?: string | null) =>
  ({ transferStatus, delegation }) as Models.Domain
const none = { total: 0, flagged: 0 }
const clean = { total: 3, flagged: 0 }
const flagged = { total: 3, flagged: 1 }

describe('getDelegationState', () => {
  test.each([
    ['pending_registry', undefined, none, 'transferring'],
    ['pending_registry', null, none, 'copying'],
    ['pending_registry', 'pending', clean, 'scheduled'],
    ['pending_owner', 'review', flagged, 'review'],
    ['pending_registry', 'review', clean, 'unconfirmed'],
    ['pending_registry', 'review', none, 'empty'],
    ['pending_registry', 'review', null, null],
    ['pending_registry', 'external', clean, 'external'],
    ['completed', 'review', flagged, 'held'],
    ['completed', 'review', none, 'heldEmpty'],
    ['completed', 'pending', clean, 'switching'],
    ['completed', 'failed', clean, 'switchFailed'],
    ['completed', 'external', clean, 'kept'],
    ['completed', 'switched', clean, null],
    ['completed', 'switched', flagged, 'switchedReview'],
    ['completed', null, clean, null],
    ['completed', undefined, clean, null],
    ['cancelled', 'review', flagged, 'transferFailed'],
    ['', null, clean, null],
  ] as const)('%s with %s', (status, delegation, records, state) => {
    expect(getDelegationState(domain(status, delegation), records)).toBe(state)
  })
})

test('only a change the worker is about to make is worth polling for', () => {
  expect(isDelegationSettling(domain('pending_registry', null))).toBe(true)
  expect(isDelegationSettling(domain('completed', 'pending'))).toBe(true)
  expect(isDelegationSettling(domain('pending_registry', 'pending'))).toBe(
    false,
  )
  expect(isDelegationSettling(domain('pending_registry'))).toBe(false)
  expect(isDelegationSettling(domain('completed', 'review'))).toBe(false)
})

test('only a provider forwarding host counts as forwarding', () => {
  const is = (type: string, value: string) =>
    isProviderForwarding({ type, value } as never)
  expect(is('MX', 'fwd1.porkbun.com')).toBe(true)
  expect(is('ALIAS', 'uixie.porkbun.com.')).toBe(true)
  expect(is('MX', 'eforward3.registrar-servers.com')).toBe(true)
  expect(is('CNAME', 'shop.example.com')).toBe(false)
  expect(is('CNAME', 'www.porkbun.com')).toBe(false)
  expect(is('CNAME', 'fwd-other.porkbun.com')).toBe(false)
  expect(is('TXT', 'fwd1.porkbun.com')).toBe(false)
  expect(is('CNAME', 'fwd1.porkbun.com.example.com')).toBe(false)
})
