import { describe, expect, test } from 'bun:test'
import type { EJsonObject } from '../../src/lib/mongo/ejson'
import {
  MONGO_CLUSTERED_INDEX_LABEL,
  summarizeExplain,
} from '../../src/lib/mongo/explain'

const n = (value: number) => ({ $numberInt: String(value) })

/** An explain reply as MongoDB 8.0 sends it for one winning stage. */
function explain(stage: EJsonObject): EJsonObject {
  return {
    explainVersion: '1',
    queryPlanner: { namespace: 'shop.orders', winningPlan: stage },
    executionStats: {
      nReturned: n(1),
      executionTimeMillis: n(0),
      totalKeysExamined: n(1),
      totalDocsExamined: n(1),
      executionStages: { ...stage, nReturned: n(1) },
    },
  }
}

describe('summarizeExplain', () => {
  test('reports IDHACK as the _id index', () => {
    const summary = summarizeExplain(explain({ stage: 'IDHACK' }))
    expect(summary.indexes).toEqual(['_id_'])
    expect(summary.stages?.keyPattern).toBe('{ _id: 1 }')
    expect(summary.collectionScan).toBe(false)
  })

  test('reads the express stages of MongoDB 8.0', () => {
    // These stages give the key pattern as text.
    const summary = summarizeExplain(
      explain({
        stage: 'EXPRESS_IXSCAN',
        keyPattern: '{ _id: 1 }',
        indexName: '_id_',
      }),
    )
    expect(summary.indexes).toEqual(['_id_'])
    expect(summary.stages?.keyPattern).toBe('{ _id: 1 }')
    expect(
      summarizeExplain(explain({ stage: 'EXPRESS_UPDATE' })).indexes,
    ).toEqual(['_id_'])
  })

  test('reports a clustered scan as the clustered index', () => {
    for (const stage of ['CLUSTERED_IXSCAN', 'EXPRESS_CLUSTERED_IXSCAN']) {
      expect(summarizeExplain(explain({ stage })).indexes).toEqual([
        MONGO_CLUSTERED_INDEX_LABEL,
      ])
    }
  })

  test('still reports a collection scan with no index', () => {
    const summary = summarizeExplain(explain({ stage: 'COLLSCAN' }))
    expect(summary.indexes).toEqual([])
    expect(summary.collectionScan).toBe(true)
  })
})
