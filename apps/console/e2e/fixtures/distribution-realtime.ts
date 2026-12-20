import type { Page, WebSocketRoute } from '@playwright/test'

export type DistributionRealtime = {
  connected(): Promise<void>
  emit(events: string[], payload: Record<string, unknown>): void
}

export type DistributionRealtimeOptions = {
  user: Record<string, unknown>
  channels: string[]
}

type Connection = {
  socket: WebSocketRoute
  subscriptions: Map<string, string[]>
}

type Frame = {
  type?: string
  data?: unknown
}

type Emitted = {
  events: string[]
  payload: Record<string, unknown>
  timestamp: string
  delivered: Set<string>
}

type SubscriptionRow = {
  subscriptionId?: string
  channels?: string[]
}

function parseFrame(message: string | Buffer): Frame {
  try {
    const frame: unknown = JSON.parse(String(message))
    return frame && typeof frame === 'object' ? (frame as Frame) : {}
  } catch {
    return {}
  }
}

function rows(data: unknown): SubscriptionRow[] {
  return Array.isArray(data) ? (data as SubscriptionRow[]) : []
}

/**
 * Mocks every Realtime socket the Console opens, on the main and the regional
 * host, and delivers events to the subscriptions of each open connection that
 * listen on one of `channels`, replaying earlier events to late subscriptions.
 */
export async function mockDistributionRealtime(
  page: Page,
  { user, channels }: DistributionRealtimeOptions,
): Promise<DistributionRealtime> {
  const connections = new Set<Connection>()
  const waiters: (() => void)[] = []
  const history: Emitted[] = []

  const listening = (connection: Connection) =>
    [...connection.subscriptions].filter(([, subscribed]) =>
      subscribed.some((channel) => channels.includes(channel)),
    )

  const deliver = (connection: Connection, emitted: Emitted) => {
    const subscriptions = listening(connection)
      .map(([id]) => id)
      .filter((id) => !emitted.delivered.has(id))
    if (!subscriptions.length) return
    subscriptions.forEach((id) => emitted.delivered.add(id))
    connection.socket.send(
      JSON.stringify({
        type: 'event',
        data: {
          events: emitted.events,
          channels,
          timestamp: emitted.timestamp,
          payload: emitted.payload,
          subscriptions,
        },
      }),
    )
  }

  const settle = () => {
    if ([...connections].some((connection) => listening(connection).length)) {
      waiters.splice(0).forEach((resolve) => resolve())
    }
  }

  await page.routeWebSocket(
    (url) => url.pathname.endsWith('/v1/realtime'),
    (socket) => {
      const connection: Connection = { socket, subscriptions: new Map() }
      connections.add(connection)

      socket.onMessage((message) => {
        const frame = parseFrame(message)
        if (frame.type === 'ping') {
          socket.send(JSON.stringify({ type: 'pong' }))
        }
        if (frame.type === 'subscribe') {
          for (const row of rows(frame.data)) {
            if (row.subscriptionId) {
              connection.subscriptions.set(
                row.subscriptionId,
                row.channels ?? [],
              )
            }
          }
          history.forEach((emitted) => deliver(connection, emitted))
          settle()
        }
        if (frame.type === 'unsubscribe') {
          for (const row of rows(frame.data)) {
            if (row.subscriptionId) {
              connection.subscriptions.delete(row.subscriptionId)
            }
          }
        }
      })

      socket.onClose((code, reason) => {
        connections.delete(connection)
        socket.close({ code, reason })
      })

      socket.send(
        JSON.stringify({ type: 'connected', data: { channels: [], user } }),
      )
    },
  )

  return {
    connected: () =>
      new Promise((resolve) => {
        waiters.push(resolve)
        settle()
      }),
    emit: (events, payload) => {
      const emitted: Emitted = {
        events,
        payload,
        timestamp: new Date().toISOString(),
        delivered: new Set(),
      }
      history.push(emitted)
      connections.forEach((connection) => deliver(connection, emitted))
    },
  }
}
