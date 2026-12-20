/**
 * Readers for MongoDB `explain` output, for the visual plan.
 *
 * MongoDB returns several shapes: the classic engine puts the plan at
 * `queryPlanner.winningPlan`, the slot-based engine (7.0+) at
 * `queryPlanner.winningPlan.queryPlan`, and an aggregation either the same
 * (when the whole pipeline is pushed into the query) or a `stages` list whose
 * first entry is a `$cursor`. Execution stages come from
 * `executionStats.executionStages`.
 */
import {
  formatShell,
  isEJsonObject,
  numberValue,
  type EJson,
  type EJsonObject,
} from './ejson'

export type MongoPlanStage = {
  stage: string
  indexName: string | null
  keyPattern: string | null
  direction: string | null
  nReturned: number | null
  docsExamined: number | null
  keysExamined: number | null
  executionTimeMillisEstimate: number | null
  filter: string | null
  children: MongoPlanStage[]
}

export type MongoExplainSummary = {
  namespace: string | null
  /** `classic` or `sbe` (slot-based execution). */
  engine: string | null
  stages: MongoPlanStage | null
  /** Aggregation stages that ran after the query (`$group`, `$lookup`, …). */
  pipelineStages: {
    name: string
    nReturned: number | null
    executionTimeMillisEstimate: number | null
  }[]
  nReturned: number | null
  executionTimeMillis: number | null
  totalKeysExamined: number | null
  totalDocsExamined: number | null
  indexes: string[]
  collectionScan: boolean
  inMemorySort: boolean
  rejectedPlans: number
  /** Documents examined per document returned; 1 is ideal. */
  efficiency: number | null
}

function readStage(node: EJson | undefined): MongoPlanStage | null {
  if (!isEJsonObject(node)) return null
  const stage = typeof node.stage === 'string' ? node.stage : null
  if (!stage) {
    // SBE wraps the plan in `queryPlan`.
    if (isEJsonObject(node.queryPlan)) return readStage(node.queryPlan)
    return null
  }
  const children: MongoPlanStage[] = []
  const inputs = [
    node.inputStage,
    ...(Array.isArray(node.inputStages) ? node.inputStages : []),
  ]
  for (const input of inputs) {
    const child = readStage(input)
    if (child) children.push(child)
  }
  for (const key of [
    'outerStage',
    'innerStage',
    'thenStage',
    'elseStage',
  ] as const) {
    const child = readStage(node[key])
    if (child) children.push(child)
  }
  const implied = impliedIndex(stage)
  return {
    stage,
    indexName:
      typeof node.indexName === 'string' ? node.indexName : implied.indexName,
    // Express stages (8.0) give the key pattern as text.
    keyPattern: isEJsonObject(node.keyPattern)
      ? formatShell(node.keyPattern, 0)
      : typeof node.keyPattern === 'string'
        ? node.keyPattern
        : implied.keyPattern,
    direction: typeof node.direction === 'string' ? node.direction : null,
    nReturned: numberValue(node.nReturned),
    docsExamined: numberValue(node.docsExamined),
    keysExamined: numberValue(node.keysExamined),
    executionTimeMillisEstimate: numberValue(node.executionTimeMillisEstimate),
    filter: isEJsonObject(node.filter) ? formatShell(node.filter, 0) : null,
    children,
  }
}

/** Name of the clustered index in a plan, which does not report its name. */
export const MONGO_CLUSTERED_INDEX_LABEL = '_id (clustered)'

/**
 * The index a stage uses without naming it: `IDHACK` and the 8.0 express
 * stages (`EXPRESS_IXSCAN`, `EXPRESS_UPDATE`, `EXPRESS_DELETE`) look up `_id`
 * on the `_id_` index, and `CLUSTERED_IXSCAN` /
 * `EXPRESS_CLUSTERED_IXSCAN` read a clustered collection in `_id` order.
 */
function impliedIndex(stage: string): {
  indexName: string | null
  keyPattern: string | null
} {
  if (stage.includes('CLUSTERED_IXSCAN')) {
    return { indexName: MONGO_CLUSTERED_INDEX_LABEL, keyPattern: '{ _id: 1 }' }
  }
  if (stage === 'IDHACK' || stage.startsWith('EXPRESS_')) {
    return { indexName: '_id_', keyPattern: '{ _id: 1 }' }
  }
  return { indexName: null, keyPattern: null }
}

function walk(
  stage: MongoPlanStage | null,
  visit: (stage: MongoPlanStage) => void,
): void {
  if (!stage) return
  visit(stage)
  for (const child of stage.children) walk(child, visit)
}

/** The explain document that holds `queryPlanner`, wherever it sits. */
function plannerRoot(explain: EJsonObject): EJsonObject | null {
  if (isEJsonObject(explain.queryPlanner)) return explain
  const stages = Array.isArray(explain.stages) ? explain.stages : []
  const first = stages[0]
  if (isEJsonObject(first) && isEJsonObject(first.$cursor)) return first.$cursor
  // Sharded or nested shapes keep the plan one level down.
  if (isEJsonObject(explain.shards)) {
    const shard = Object.values(explain.shards)[0]
    if (isEJsonObject(shard)) return plannerRoot(shard)
  }
  return null
}

export function summarizeExplain(explain: EJsonObject): MongoExplainSummary {
  const root = plannerRoot(explain) ?? explain
  const planner = isEJsonObject(root.queryPlanner) ? root.queryPlanner : {}
  const executionStats = isEJsonObject(root.executionStats)
    ? root.executionStats
    : null
  const winning = isEJsonObject(planner.winningPlan)
    ? planner.winningPlan
    : null
  const executed = executionStats
    ? readStage(executionStats.executionStages)
    : null
  const planned = readStage(winning)
  const stages = executed ?? planned

  const indexes = new Set<string>()
  let collectionScan = false
  let inMemorySort = false
  walk(stages, (stage) => {
    if (stage.indexName) indexes.add(stage.indexName)
    if (stage.stage === 'COLLSCAN') collectionScan = true
    if (stage.stage === 'SORT') inMemorySort = true
  })
  // SBE plans name the index on the planner tree only.
  if (executed && planned) {
    walk(planned, (stage) => {
      if (stage.indexName) indexes.add(stage.indexName)
      if (stage.stage === 'COLLSCAN') collectionScan = true
      if (stage.stage === 'SORT') inMemorySort = true
    })
  }

  const pipelineStages = (Array.isArray(explain.stages) ? explain.stages : [])
    .filter(isEJsonObject)
    .filter((stage) => !('$cursor' in stage))
    .map((stage) => {
      const name =
        Object.keys(stage).find((key) => key.startsWith('$')) ?? 'stage'
      return {
        name,
        nReturned: numberValue(stage.nReturned),
        executionTimeMillisEstimate: numberValue(
          stage.executionTimeMillisEstimate,
        ),
      }
    })

  const nReturned = numberValue(executionStats?.nReturned)
  const totalDocsExamined = numberValue(executionStats?.totalDocsExamined)
  const totalKeysExamined = numberValue(executionStats?.totalKeysExamined)
  const examined = Math.max(totalDocsExamined ?? 0, totalKeysExamined ?? 0)
  return {
    namespace: typeof planner.namespace === 'string' ? planner.namespace : null,
    engine:
      typeof explain.explainVersion === 'string'
        ? explain.explainVersion === '2'
          ? 'sbe'
          : 'classic'
        : null,
    stages,
    pipelineStages,
    nReturned,
    executionTimeMillis: numberValue(executionStats?.executionTimeMillis),
    totalKeysExamined,
    totalDocsExamined,
    indexes: Array.from(indexes),
    collectionScan,
    inMemorySort,
    rejectedPlans: Array.isArray(planner.rejectedPlans)
      ? planner.rejectedPlans.length
      : 0,
    efficiency: queryEfficiency(nReturned, examined, executionStats !== null),
  }
}

function queryEfficiency(
  nReturned: number | null,
  examined: number,
  executed: boolean,
): number | null {
  if (!executed || nReturned === null) return null
  if (nReturned === 0) return examined === 0 ? 1 : null
  return examined / nReturned
}
