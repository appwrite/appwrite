/**
 * The generated `Mongo` service plus `createExecution`, which Cloud does not
 * expose for MongoDB yet. It mirrors `postgresql.createExecution` and
 * `mysql.createExecution` with a command document in place of SQL:
 *
 *   POST /v1/mongo/{databaseId}/executions
 *   { command: string, timeoutSeconds?: number }
 *
 * `command` is one database command as canonical Extended JSON v2
 * (`{"find":"orders","filter":{},"limit":{"$numberInt":"20"}}`). A top-level
 * `$db` runs it against another database (`admin` for `$currentOp`,
 * `killOp` and `renameCollection`); without one it runs against the
 * database's own. The reply is a `DedicatedDatabaseExecution`: `rows` holds
 * the cursor's first batch, or the command reply as a single row, in
 * canonical Extended JSON. Delete this file for the generated method once a
 * Console SDK release carries it.
 */

import { Mongo as GeneratedMongo } from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'

export class Mongo extends GeneratedMongo {
  createExecution(params: {
    databaseId: string
    command: string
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
