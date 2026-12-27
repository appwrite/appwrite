/**
 * The generated `Mongo` service plus `createExecution`, which no published
 * Console SDK carries yet (appwrite-labs/cloud#9092). It sends the same request
 * as the generated method:
 *
 *   POST /v1/mongo/{databaseId}/executions
 *   { command: object, timeoutSeconds?: number }
 *
 * `command` is one `runCommand` document in canonical Extended JSON v2, for
 * example `{"find":"orders","filter":{},"limit":{"$numberInt":"20"}}`. The
 * reply is a `DedicatedDatabaseExecution`: `rows` holds the cursor's first
 * batch, or the command reply as a single row, in canonical Extended JSON.
 * Delete this file for the generated method once a Console SDK release
 * carries it.
 */

import { Mongo as GeneratedMongo } from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'

export class Mongo extends GeneratedMongo {
  createExecution(params: {
    databaseId: string
    command: object
    timeoutSeconds?: number | null
  }): Promise<Models.DedicatedDatabaseExecution> {
    const payload: Record<string, unknown> = { command: params.command }
    if (typeof params.timeoutSeconds === 'number') {
      payload.timeoutSeconds = params.timeoutSeconds
    }
    return this.client.call(
      'post',
      new URL(
        `${this.client.config.endpoint}/mongo/${encodeURIComponent(params.databaseId)}/executions`,
      ),
      {
        'X-Appwrite-Project': this.client.config.project,
        'content-type': 'application/json',
        accept: 'application/json',
      },
      payload,
    )
  }
}
