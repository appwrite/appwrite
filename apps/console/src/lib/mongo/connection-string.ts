/**
 * Reads a MongoDB connection string without `new URL`, which throws on a
 * seed list like `mongodb://user:pass@a:27017,b:27017/db`.
 *
 * Shape: `mongodb[+srv]://[user[:password]@]host[:port][,host...][/[database]][?options]`.
 */

const MONGO_SCHEME = 'mongodb://'
const MONGO_SRV_SCHEME = 'mongodb+srv://'

export function isMongoConnectionString(uri: string): boolean {
  const lower = uri.trim().toLowerCase()
  return lower.startsWith(MONGO_SCHEME) || lower.startsWith(MONGO_SRV_SCHEME)
}

type MongoConnectionStringParts = {
  /** Everything up to and including `://`. */
  scheme: string
  /** `user:password@hosts`, without the leading scheme. */
  authority: string
  /** The database in the path, still percent-encoded. */
  path: string
  /** Options after `?`, without the `?` or a trailing `#fragment`. */
  query: string
}

function splitMongoConnectionString(
  uri: string,
): MongoConnectionStringParts | null {
  const value = uri.trim()
  if (!isMongoConnectionString(value)) return null
  const schemeEnd = value.indexOf('://') + 3
  const scheme = value.slice(0, schemeEnd)
  let rest = value.slice(schemeEnd)
  const hash = rest.indexOf('#')
  if (hash !== -1) rest = rest.slice(0, hash)
  // A valid userinfo is percent-encoded, so the first `/` or `?` ends the
  // host list.
  const slash = rest.indexOf('/')
  const question = rest.indexOf('?')
  const authorityEnd = Math.min(
    slash === -1 ? rest.length : slash,
    question === -1 ? rest.length : question,
  )
  const authority = rest.slice(0, authorityEnd)
  const tail = rest.slice(authorityEnd)
  const queryStart = tail.indexOf('?')
  const pathPart = queryStart === -1 ? tail : tail.slice(0, queryStart)
  return {
    scheme,
    authority,
    path: pathPart.startsWith('/') ? pathPart.slice(1) : pathPart,
    query: queryStart === -1 ? '' : tail.slice(queryStart + 1),
  }
}

function decode(value: string): string {
  try {
    return decodeURIComponent(value)
  } catch {
    return value
  }
}

/** URI options by lowercase name; MongoDB option names ignore case. */
function mongoConnectionStringOptions(uri: string): Map<string, string> {
  const options = new Map<string, string>()
  const parts = splitMongoConnectionString(uri)
  if (!parts?.query) return options
  for (const [key, value] of new URLSearchParams(parts.query)) {
    options.set(key.toLowerCase(), value)
  }
  return options
}

/** The database in the path, decoded; empty when the URI names none. */
export function mongoConnectionStringDatabase(uri: string): string {
  const parts = splitMongoConnectionString(uri)
  return parts ? decode(parts.path) : ''
}

/** The `authSource` option, when the URI sets one. */
export function mongoConnectionStringAuthSource(
  uri: string,
): string | undefined {
  const value = mongoConnectionStringOptions(uri).get('authsource')
  return value ? value : undefined
}

/**
 * Whether a client connects over TLS. `tls` (or the older `ssl`) decides
 * when set; otherwise `mongodb+srv://` turns TLS on and `mongodb://` leaves
 * it off, as the drivers do.
 */
export function mongoConnectionStringTls(uri: string): boolean {
  const options = mongoConnectionStringOptions(uri)
  const explicit = options.get('tls') ?? options.get('ssl')
  if (explicit !== undefined) return explicit.toLowerCase() === 'true'
  return uri.trim().toLowerCase().startsWith(MONGO_SRV_SCHEME)
}

/**
 * Replaces the password with `mask`: whatever sits between `user:` and the
 * last `@` before the host list, however it is encoded.
 */
export function maskMongoConnectionStringPassword(
  uri: string,
  mask: string,
): string {
  const parts = splitMongoConnectionString(uri)
  if (!parts) return uri
  const at = parts.authority.lastIndexOf('@')
  if (at === -1) return uri
  const colon = parts.authority.indexOf(':')
  if (colon === -1 || colon > at || colon === at - 1) return uri
  const start = uri.indexOf(parts.scheme) + parts.scheme.length
  return `${uri.slice(0, start + colon + 1)}${mask}${uri.slice(start + at)}`
}
