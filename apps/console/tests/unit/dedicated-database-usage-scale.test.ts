import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import { dedicatedDatabaseEventFetchQueries } from '@/lib/usage/dedicated-databases-usage'
import { scaleGaugeList, scaleGaugeValue } from '@/lib/usage/gauge-scale'

describe('dedicated database event queries', () => {
  test('never filter on ordinal, which listEvents rejects', () => {
    const queries = dedicatedDatabaseEventFetchQueries('db1')

    expect(queries.some((query) => query.includes('ordinal'))).toBe(false)
    expect(queries.some((query) => query.includes('"resourceId"'))).toBe(true)
    expect(queries.some((query) => query.includes('"service"'))).toBe(true)
  })
})

describe('gauge scale', () => {
  test('reads qps and iops from thousandths', () => {
    expect(scaleGaugeValue('dedicatedDatabases.iopsRead', 250)).toBe(0.25)
    expect(scaleGaugeValue('dedicatedDatabases.iopsWrite', 1500)).toBe(1.5)
    expect(scaleGaugeValue('dedicatedDatabases.qps', 42)).toBe(0.042)
  })

  test('leaves every other gauge as stored', () => {
    expect(scaleGaugeValue('dedicatedDatabases.cpu', 42)).toBe(42)
    expect(scaleGaugeValue('dedicatedDatabases.storage', 1024)).toBe(1024)
  })

  test('scales only the milli series of a list', () => {
    const list = {
      interval: '1h',
      metrics: [
        {
          metric: 'dedicatedDatabases.iopsRead',
          points: [{ time: 't', value: 700 }],
        },
        { metric: 'dedicatedDatabases.cpu', points: [{ time: 't', value: 7 }] },
      ],
    } as unknown as Models.UsageGaugeList

    const scaled = scaleGaugeList(list)

    expect(scaled.metrics[0].points[0].value).toBe(0.7)
    expect(scaled.metrics[1].points[0].value).toBe(7)
  })
})
