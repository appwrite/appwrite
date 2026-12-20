/**
 * Hand-written Sandboxes client: the sandboxes API is Cloud only and has not
 * shipped in a Console SDK release yet, so the generated SDK carries no
 * `Sandboxes` service. Keep it in step with Cloud's
 * `src/Appwrite/Cloud/Platform/Modules/Sandboxes`, and delete this folder for
 * the generated one once it ships.
 */

import type { Client } from '@appwrite.io/console'

import type {
  Sandbox,
  SandboxExecution,
  SandboxFileList,
  SandboxList,
  SandboxOutput,
  SandboxPort,
  SandboxPortList,
  SandboxProcess,
  SandboxProcessList,
} from './models'

export class Sandboxes {
  client: Client

  constructor(client: Client) {
    this.client = client
  }

  /** List the project's sandboxes. */
  list(
    params: { queries?: string[]; total?: boolean } = {},
  ): Promise<SandboxList> {
    const payload: Record<string, unknown> = {}
    if (typeof params.queries !== 'undefined') {
      payload['queries'] = params.queries
    }
    if (typeof params.total !== 'undefined') {
      payload['total'] = params.total
    }
    return this.client.call(
      'GET',
      this.uri('/sandboxes'),
      this.headers(),
      payload,
    )
  }

  /**
   * Create a sandbox. It starts in `creating` and turns `ready` once the
   * orchestrator has claimed a workspace for it.
   */
  create(params: {
    sandboxId: string
    specification?: string
    timeout?: number
    idleTimeout?: number
    variables?: Record<string, string>
  }): Promise<Sandbox> {
    const payload: Record<string, unknown> = {
      sandboxId: params.sandboxId,
    }
    for (const key of [
      'specification',
      'timeout',
      'idleTimeout',
      'variables',
    ] as const) {
      if (typeof params[key] !== 'undefined') payload[key] = params[key]
    }
    return this.client.call(
      'POST',
      this.uri('/sandboxes'),
      this.json(),
      payload,
    )
  }

  get(params: { sandboxId: string }): Promise<Sandbox> {
    return this.client.call(
      'GET',
      this.uri(this.sandbox(params.sandboxId)),
      this.headers(),
      {},
    )
  }

  delete(params: { sandboxId: string }): Promise<unknown> {
    return this.client.call(
      'DELETE',
      this.uri(this.sandbox(params.sandboxId)),
      this.json(),
      {},
    )
  }

  /**
   * Stop or start a sandbox. `stopped` saves its files and frees its compute;
   * `ready` brings it back with them, at a new sandbox URL.
   */
  updateStatus(params: {
    sandboxId: string
    status: 'stopped' | 'ready'
  }): Promise<Sandbox> {
    return this.client.call(
      'PATCH',
      this.uri(`${this.sandbox(params.sandboxId)}/status`),
      this.json(),
      { status: params.status },
    )
  }

  /**
   * Create a new sandbox from this one's files. A running sandbox is saved
   * first and keeps running; a stopped one is forked from what it saved. The
   * fork gets the same size, timeouts and variables, and its own URLs.
   */
  createFork(params: { sandboxId: string; forkId?: string }): Promise<Sandbox> {
    const payload: Record<string, unknown> = {}
    if (typeof params.forkId !== 'undefined') payload['forkId'] = params.forkId
    return this.client.call(
      'POST',
      this.uri(`${this.sandbox(params.sandboxId)}/forks`),
      this.json(),
      payload,
    )
  }

  /** Run a command to completion. 409 while another command runs. */
  createExecution(params: {
    sandboxId: string
    command: string
    timeout?: number
  }): Promise<SandboxExecution> {
    const payload: Record<string, unknown> = { command: params.command }
    if (typeof params.timeout !== 'undefined')
      payload['timeout'] = params.timeout
    return this.client.call(
      'POST',
      this.uri(`${this.sandbox(params.sandboxId)}/executions`),
      this.json(),
      payload,
    )
  }

  /** List a directory of the sandbox workspace. */
  listFiles(params: {
    sandboxId: string
    path: string
  }): Promise<SandboxFileList> {
    return this.client.call(
      'GET',
      this.uri(`${this.sandbox(params.sandboxId)}/files`),
      this.headers(),
      { path: params.path },
    )
  }

  /** Upload a whole file (at most 5 MB), creating its parent directories. */
  createFile(params: {
    sandboxId: string
    path: string
    file: File
  }): Promise<unknown> {
    return this.client.call(
      'POST',
      this.uri(`${this.sandbox(params.sandboxId)}/files`),
      { ...this.headers(), 'content-type': 'multipart/form-data' },
      { path: params.path, file: params.file },
    )
  }

  /** Download a file's bytes. */
  getFileDownload(params: {
    sandboxId: string
    path: string
  }): Promise<ArrayBuffer> {
    return this.client.call(
      'GET',
      this.uri(`${this.sandbox(params.sandboxId)}/files/download`),
      this.headers(),
      { path: params.path },
      'arrayBuffer',
    )
  }

  /** Delete a file or a whole directory tree. */
  deleteFile(params: { sandboxId: string; path: string }): Promise<unknown> {
    return this.client.call(
      'DELETE',
      this.uri(`${this.sandbox(params.sandboxId)}/files`),
      this.json(),
      { path: params.path },
    )
  }

  /**
   * Start a background process, or with `pty` a terminal of `cols` by `rows`.
   * An empty command on a terminal is an interactive shell.
   */
  createProcess(params: {
    sandboxId: string
    command?: string
    pty?: boolean
    cols?: number
    rows?: number
  }): Promise<SandboxProcess> {
    const payload: Record<string, unknown> = {}
    for (const key of ['command', 'pty', 'cols', 'rows'] as const) {
      if (typeof params[key] !== 'undefined') payload[key] = params[key]
    }
    return this.client.call(
      'POST',
      this.uri(`${this.sandbox(params.sandboxId)}/processes`),
      this.json(),
      payload,
    )
  }

  listProcesses(params: { sandboxId: string }): Promise<SandboxProcessList> {
    return this.client.call(
      'GET',
      this.uri(`${this.sandbox(params.sandboxId)}/processes`),
      this.headers(),
      {},
    )
  }

  getProcess(params: {
    sandboxId: string
    processId: string
  }): Promise<SandboxProcess> {
    return this.client.call(
      'GET',
      this.uri(this.process(params.sandboxId, params.processId)),
      this.headers(),
      {},
    )
  }

  /** Kill a process's whole tree if it still runs, and forget it. */
  deleteProcess(params: {
    sandboxId: string
    processId: string
  }): Promise<unknown> {
    return this.client.call(
      'DELETE',
      this.uri(this.process(params.sandboxId, params.processId)),
      this.json(),
      {},
    )
  }

  /** Output at or after `offset`, waiting up to `wait` seconds (at most 30) for some. */
  getProcessOutput(params: {
    sandboxId: string
    processId: string
    offset?: number
    wait?: number
  }): Promise<SandboxOutput> {
    const payload: Record<string, unknown> = {}
    if (typeof params.offset !== 'undefined') payload['offset'] = params.offset
    if (typeof params.wait !== 'undefined') payload['wait'] = params.wait
    return this.client.call(
      'GET',
      this.uri(`${this.process(params.sandboxId, params.processId)}/output`),
      this.headers(),
      payload,
    )
  }

  /** Write to a process's stdin, or type into its terminal. 409 once it has exited. */
  createProcessInput(params: {
    sandboxId: string
    processId: string
    data: string
  }): Promise<unknown> {
    return this.client.call(
      'POST',
      this.uri(`${this.process(params.sandboxId, params.processId)}/input`),
      this.json(),
      { data: params.data },
    )
  }

  /** Resize a process's terminal. 400 for a process without one. */
  updateProcessSize(params: {
    sandboxId: string
    processId: string
    cols: number
    rows: number
  }): Promise<SandboxProcess> {
    return this.client.call(
      'PATCH',
      this.uri(`${this.process(params.sandboxId, params.processId)}/size`),
      this.json(),
      { cols: params.cols, rows: params.rows },
    )
  }

  /**
   * Ports processes in the sandbox listen on, and ports exposed to the
   * public, each with its URL once exposed. Read on demand, so a server
   * started a moment ago is listed. 409 while another command runs in the
   * sandbox.
   */
  listPorts(params: { sandboxId: string }): Promise<SandboxPortList> {
    return this.client.call(
      'GET',
      this.uri(`${this.sandbox(params.sandboxId)}/ports`),
      this.headers(),
      {},
    )
  }

  /** Make a port public: it gets its own URL, served while something listens on it. */
  createPort(params: {
    sandboxId: string
    port: number
  }): Promise<SandboxPort> {
    return this.client.call(
      'POST',
      this.uri(`${this.sandbox(params.sandboxId)}/ports`),
      this.json(),
      { port: params.port },
    )
  }

  /** Make a public port private again. Its URL stops working at once. */
  deletePort(params: { sandboxId: string; port: number }): Promise<unknown> {
    return this.client.call(
      'DELETE',
      this.uri(`${this.sandbox(params.sandboxId)}/ports/${params.port}`),
      this.json(),
      {},
    )
  }

  private sandbox(sandboxId: string): string {
    return `/sandboxes/${encodeURIComponent(sandboxId)}`
  }

  private process(sandboxId: string, processId: string): string {
    return `${this.sandbox(sandboxId)}/processes/${encodeURIComponent(processId)}`
  }

  private uri(apiPath: string): URL {
    return new URL(this.client.config.endpoint + apiPath)
  }

  private headers(): Record<string, string> {
    return {
      'X-Appwrite-Project': this.client.config.project,
      accept: 'application/json',
    }
  }

  private json(): Record<string, string> {
    return { ...this.headers(), 'content-type': 'application/json' }
  }
}
