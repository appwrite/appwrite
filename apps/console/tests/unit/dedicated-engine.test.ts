import { describe, expect, spyOn, test } from 'bun:test'
import { Client, Mysql, Postgresql, type Models } from '@appwrite.io/console'
import { getDedicatedDatabaseCreatePricing } from '@/lib/database-create-pricing'
import { resetDedicatedDatabaseCredentials } from '@/lib/databases/dedicated-engine'

const operation: Models.DedicatedDatabaseOperation = {
  $id: 'rotation',
  databaseId: 'orders',
  $createdAt: '2026-01-01T00:00:00.000Z',
  type: 'credentials',
  status: 'queued',
  attempts: 0,
  errorCode: '',
  errorMessage: '',
}

describe('dedicated database password rotation', () => {
  test('waits for the requested operation before fetching the updated database', async () => {
    const client = new Client()
    const operations: Models.DedicatedDatabaseOperationList = {
      total: 2,
      operations: [
        { ...operation, $id: 'another', status: 'failed' },
        { ...operation, status: 'completed' },
      ],
    }
    const updated = { $id: 'orders', credentialGeneration: 2 }
    const call = spyOn(client, 'call')
      .mockResolvedValueOnce(operation)
      .mockResolvedValueOnce(operations)
      .mockResolvedValueOnce(updated)

    const result = await resetDedicatedDatabaseCredentials(
      new Postgresql(client),
      'orders',
    )

    expect(result.$id).toBe('orders')
    expect(result.credentialGeneration).toBe(2)
    expect(call.mock.calls.map(([, url]) => url.pathname)).toEqual([
      '/v1/postgresql/orders/credentials',
      '/v1/postgresql/orders/operations',
      '/v1/postgresql/orders',
    ])
  })

  test('reports failed operations without reading stale credentials', async () => {
    const client = new Client()
    const call = spyOn(client, 'call').mockResolvedValueOnce({
      ...operation,
      status: 'failed',
      errorMessage: 'Rotation failed',
    })

    await expect(
      resetDedicatedDatabaseCredentials(new Mysql(client), 'orders'),
    ).rejects.toThrow('Rotation failed')
    expect(call).toHaveBeenCalledTimes(1)
  })
})

test('uses the selected specification rates, including free add-ons', () => {
  expect(
    getDedicatedDatabaseCreatePricing(undefined, {
      replicaRate: 0.75,
      pitrRate: 0,
    }),
  ).toMatchObject({
    haReplicaRate: 0.75,
    pitrRate: 0,
  })
})
