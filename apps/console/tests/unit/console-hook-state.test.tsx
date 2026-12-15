import {
  afterAll,
  afterEach,
  expect,
  setSystemTime,
  spyOn,
  test,
} from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'

GlobalRegistrator.register()
const { act, cleanup, renderHook, waitFor } = await import(
  '@testing-library/react'
)
const { useEventCallback } = await import('../../src/hooks/use-event-callback')
const { useSyncStateFromServer } = await import(
  '../../src/hooks/use-sync-state-from-server'
)
const { useDatabaseMonitorChartFilters } = await import(
  '../../src/hooks/use-database-monitor-chart-filters'
)

afterEach(() => {
  cleanup()
  setSystemTime()
})
afterAll(async () => {
  await GlobalRegistrator.unregister()
})

test('an installed event handler sees the latest committed values without resubscribing', () => {
  const { result, rerender } = renderHook(
    (prefix) => useEventCallback((value: number) => prefix + value),
    { initialProps: 'first-' },
  )
  const handler = result.current
  expect(handler(1)).toBe('first-1')
  rerender('second-')
  expect(result.current).toBe(handler)
  expect(handler(2)).toBe('second-2')
})

test('a background refetch preserves edits until the saved value changes', () => {
  const { result, rerender } = renderHook(
    (saved) => useSyncStateFromServer(saved),
    { initialProps: { branches: ['main'] } },
  )
  act(() => result.current[1]({ branches: ['draft'] }))
  rerender({ branches: ['main'] })
  expect(result.current[0]).toEqual({ branches: ['draft'] })

  rerender({ branches: ['release'] })
  expect(result.current[0]).toEqual({ branches: ['release'] })
})

test('monitor timestamps change on refresh and custom date ranges stay fixed', () => {
  const start = new Date('2026-01-02T12:00:00Z')
  const later = new Date('2026-01-02T12:05:00Z')
  setSystemTime(start)
  const { result, rerender } = renderHook(() =>
    useDatabaseMonitorChartFilters(),
  )
  const initial = result.current.dateRange
  expect(initial.to).toEqual(start)
  setSystemTime(later)
  rerender()
  expect(result.current.dateRange).toBe(initial)
  act(() => result.current.refreshRollingDateRange())
  expect(result.current.dateRange).toEqual({
    from: new Date('2026-01-02T11:05:00Z'),
    to: later,
  })
  expect(result.current.dateRangePresetId).toBe('1h')

  const custom = { from: new Date(2024, 0, 1), to: new Date(2024, 0, 3) }
  act(() => result.current.setDateRange(custom))
  expect(result.current.dateRangePresetId).toBeNull()
  const fixed = result.current.dateRange
  act(() => result.current.refreshRollingDateRange())
  expect(result.current.dateRange).toEqual(fixed)
  act(() => result.current.reset())
  expect(result.current.dateRangePresetId).toBe('1h')
  expect(result.current.dateRange).not.toEqual(fixed)
})

test('reauthentication starts one challenge per open and keeps input across refetches', async () => {
  const { StrictMode } = await import('react')
  const { sdk } = await import('../../src/lib/appwrite/sdk')
  const { useMfaReauth } = await import(
    '../../src/components/global/auth/MfaReauthForm'
  )
  const request = spyOn(sdk.forConsole.client, 'call').mockResolvedValue({
    $id: 'challenge',
    $createdAt: '2026-01-01T00:00:00.000Z',
    userId: 'user',
    expire: '2026-01-01T00:05:00.000Z',
  })
  const factors = {
    email: true,
    phone: false,
    totp: false,
    recoveryCode: false,
    custom: false,
  }
  try {
    const { result, rerender } = renderHook(
      (open) => useMfaReauth({ open, factors: { ...factors } }),
      { initialProps: true, wrapper: StrictMode },
    )
    await waitFor(() => expect(result.current.isChallengeReady).toBe(true))
    expect(request).toHaveBeenCalledTimes(1)
    act(() => result.current.setCode('12'))
    rerender(true)
    expect(result.current.code).toBe('12')
    expect(request).toHaveBeenCalledTimes(1)

    rerender(false)
    rerender(true)
    await waitFor(() => expect(result.current.isChallengeReady).toBe(true))
    expect(request).toHaveBeenCalledTimes(2)
    expect(result.current.code).toBe('')
  } finally {
    request.mockRestore()
  }
})
