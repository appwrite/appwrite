import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  mapDedicatedDatabaseCredentials,
  type DedicatedDatabaseCredentials,
} from '@/lib/databases/dedicated-engine'
import {
  mongoConnectionStringAuthSource,
  mongoConnectionStringDatabase,
  mongoConnectionStringTls,
} from '@/lib/mongo/connection-string'
import {
  buildMongoConnectSnippet,
  buildMongoCopyAllText,
  getMongoAuthDatabase,
  getMongoConnectionString,
  getMongoTlsEnabled,
  maskMongoConnectionStringPassword,
} from '@/lib/mongo-connect-snippets'
import {
  mongoShellCallMembers,
  MONGO_SHELL_AGGREGATION_CURSOR_METHODS,
} from '@/lib/mongo/monaco'

const MASK = '••••••••'

function credentials(
  change: Partial<DedicatedDatabaseCredentials> = {},
): DedicatedDatabaseCredentials {
  return {
    connectionString: '',
    host: 'db.example.com',
    port: 27017,
    username: 'app',
    password: 'secret',
    database: 'shop',
    tcpHost: 'db.example.com',
    tcpPort: 27017,
    tcpDatabase: 'shop',
    ssl: false,
    ...change,
  }
}

describe('mongo connection string TLS', () => {
  test.each([
    ['mongodb+srv://app:secret@cluster.example.com/shop', true],
    ['mongodb+srv://app:secret@cluster.example.com/shop?tls=false', false],
    ['mongodb://app:secret@a:27017/shop?tls=true', true],
    ['mongodb://app:secret@a:27017/shop?ssl=true', true],
    ['mongodb://app:secret@a:27017/shop?TLS=TRUE', true],
    ['mongodb://app:secret@a:27017/shop?tls=false', false],
    ['mongodb://app:secret@a:27017/shop', false],
    [
      'mongodb://app:secret@a:27017,b:27017,c:27017/shop?replicaSet=rs0&tls=true',
      true,
    ],
  ])('%s', (uri, expected) => {
    expect(mongoConnectionStringTls(uri)).toBe(expected)
  })

  test('reads the database and authSource from a seed list', () => {
    const uri =
      'mongodb://app:secret@a:27017,b:27017/shop%2Dmain?authSource=admin&tls=true'
    expect(mongoConnectionStringDatabase(uri)).toBe('shop-main')
    expect(mongoConnectionStringAuthSource(uri)).toBe('admin')
    expect(mongoConnectionStringAuthSource('mongodb://a/shop')).toBeUndefined()
  })

  test('Copy all and the details agree with the connection string', () => {
    const fromUri = credentials({
      connectionString:
        'mongodb+srv://app:secret@cluster.example.com/shop?authSource=admin',
    })
    expect(getMongoTlsEnabled(fromUri)).toBe(true)
    expect(getMongoAuthDatabase(fromUri)).toBe('admin')
    const text = buildMongoCopyAllText(fromUri)
    expect(text).toContain('TLS: required')
    expect(text).toContain('Authentication database: admin')

    const built = credentials()
    expect(getMongoTlsEnabled(built)).toBe(false)
    expect(getMongoAuthDatabase(built)).toBe('shop')
    expect(buildMongoCopyAllText(built)).toContain('TLS: off')
  })
})

describe('dedicated MongoDB credentials', () => {
  function map(connectionString: string) {
    return mapDedicatedDatabaseCredentials({
      $id: 'db1',
      connectionString,
      hostname: 'a.example.com',
      connectionPort: 27017,
      connectionUser: 'app',
      connectionPassword: 'secret',
    } as Models.DedicatedDatabase)
  }

  test('reads a seed list that new URL rejects', () => {
    const mapped = map(
      'mongodb://app:secret@a:27017,b:27017/shop?replicaSet=rs0&tls=true',
    )
    expect(mapped.database).toBe('shop')
    expect(mapped.ssl).toBe(true)
  })

  test('derives TLS from tls=true and mongodb+srv', () => {
    expect(map('mongodb://app:secret@a:27017/shop?tls=true').ssl).toBe(true)
    expect(map('mongodb+srv://app:secret@a.example.com/shop').ssl).toBe(true)
    expect(map('mongodb://app:secret@a:27017/shop').ssl).toBe(false)
  })

  test('falls back to the ID when the URI names no database', () => {
    expect(map('mongodb://app:secret@a:27017/?tls=true').database).toBe('db1')
  })
})

describe('mongo connection string masking', () => {
  const password = "p!*'()@:%x"

  test('masks a percent-encoded password with reserved characters', () => {
    const uri = getMongoConnectionString(credentials({ password }))
    expect(uri).toContain(encodeURIComponent(password))
    expect(maskMongoConnectionStringPassword(uri)).toBe(
      `mongodb://app:${MASK}@db.example.com:27017/shop?authSource=shop`,
    )
  })

  test('masks however the server encoded it', () => {
    const encoded = 'p%21%2A%27%28%29%40%3A%25x'
    expect(
      maskMongoConnectionStringPassword(
        `mongodb+srv://app:${encoded}@a.example.com,b.example.com/shop?appName=x@y`,
      ),
    ).toBe(
      `mongodb+srv://app:${MASK}@a.example.com,b.example.com/shop?appName=x@y`,
    )
  })

  test('masks a raw password up to the last @ before the host', () => {
    expect(
      maskMongoConnectionStringPassword(`mongodb://app:${password}@host/shop`),
    ).toBe(`mongodb://app:${MASK}@host/shop`)
  })

  test('leaves a URI without a password alone', () => {
    for (const uri of [
      'mongodb://host:27017/shop',
      'mongodb://app@host/shop',
      'mongodb://app:@host/shop',
    ]) {
      expect(maskMongoConnectionStringPassword(uri)).toBe(uri)
    }
  })
})

describe('mongo connect snippets', () => {
  const context = {
    credentials: credentials({ password: "it's!$x" }),
    collection: 'orders',
  }

  test('mongosh single-quotes the URI so the shell expands nothing', () => {
    const snippet = buildMongoConnectSnippet('mongosh', context, false)
    const uri = getMongoConnectionString(context.credentials)
    const firstLine = snippet.split('\n')[0]
    expect(firstLine).toBe(`mongosh '${uri.split("'").join("'\\''")}'`)
    expect(firstLine.startsWith("mongosh '")).toBe(true)
    expect(firstLine).not.toContain('"')
  })

  test('the Java dependency is pinned to a version', () => {
    expect(buildMongoConnectSnippet('java', context, false)).toContain(
      'org.mongodb:mongodb-driver-sync:5.',
    )
  })

  test('the PHP snippet names the extension the library needs', () => {
    expect(buildMongoConnectSnippet('php', context, false)).toContain(
      'pecl install mongodb',
    )
  })
})

describe('mongosh completion after a call', () => {
  test.each([
    ["db.getCollection('a-b').", 'collection'],
    ["db.getCollection('a-b').fi", 'collection'],
    ['db.getSiblingDB("x").getCollection("a.b").', 'collection'],
    ["db.getCollection('a').find({ a: 1 }).", 'cursor'],
    ['db.orders.find().sort({ a: -1 }).', 'cursor'],
    ['db.orders.aggregate([{ $match: { a: 1 } }]).', 'aggregation'],
    ['db.orders.aggregate([\n  { $match: { a: "(" } },\n]).', 'aggregation'],
    ["db.getCollection('a').aggregate([]).", 'aggregation'],
    ['db.a.aggregate([]);\ndb.b.find().', 'cursor'],
    ['db.a.aggregate([])\ndb.b.find().', 'cursor'],
  ] as const)('%s', (text, expected) => {
    expect(mongoShellCallMembers(text)).toBe(expected)
  })

  test('aggregation cursors offer no find-only methods', () => {
    const names: readonly string[] = MONGO_SHELL_AGGREGATION_CURSOR_METHODS
    for (const name of ['sort', 'skip', 'hint', 'limit']) {
      expect(names).not.toContain(name)
    }
  })
})
