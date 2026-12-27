import world from '@/data/globe.json'

export interface LandPoint {
  latitude: number
  longitude: number
  country: string
}

interface Outline {
  ring: number[][]
  west: number
  east: number
  south: number
  north: number
  country: string
}

interface WorldFeature {
  properties: Record<string, unknown>
  geometry:
    | { type: 'Polygon'; coordinates: number[][][] }
    | { type: 'MultiPolygon'; coordinates: number[][][][] }
}

let outlines: Outline[] | null = null
const cache = new Map<number, LandPoint[]>()

function readOutlines(): Outline[] {
  const { features } = world as unknown as { features: WorldFeature[] }
  return features.flatMap(({ properties, geometry }) => {
    const country =
      [properties.ISO_A2_EH, properties.WB_A2, properties.ISO_A2].find(
        (code): code is string =>
          typeof code === 'string' && code.length === 2 && code !== '-9',
      ) ?? (properties.NAME === 'Norway' ? 'NO' : '')
    const polygons =
      geometry.type === 'Polygon'
        ? [geometry.coordinates]
        : geometry.coordinates
    return polygons.map(([ring]) => ({
      ring,
      west: Math.min(...ring.map(([x]) => x)),
      east: Math.max(...ring.map(([x]) => x)),
      south: Math.min(...ring.map(([, y]) => y)),
      north: Math.max(...ring.map(([, y]) => y)),
      country,
    }))
  })
}

function contains(ring: number[][], x: number, y: number): boolean {
  let inside = false
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i]
    const [xj, yj] = ring[j]
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) {
      inside = !inside
    }
  }
  return inside
}

/** Evenly spread points that fall on land, with the country each one is in. */
export function landPoints(density: number): LandPoint[] {
  const cached = cache.get(density)
  if (cached) return cached
  outlines ??= readOutlines()
  const points: LandPoint[] = []
  for (let i = 0; i < density; i++) {
    const latitude = (Math.asin(1 - (2 * (i + 0.5)) / density) * 180) / Math.PI
    const longitude = ((i * 137.50776) % 360) - 180
    // Antarctica would only add a grey cap.
    if (latitude < -58) continue
    const found = outlines.find(
      (outline) =>
        longitude >= outline.west &&
        longitude <= outline.east &&
        latitude >= outline.south &&
        latitude <= outline.north &&
        contains(outline.ring, longitude, latitude),
    )
    if (found) points.push({ latitude, longitude, country: found.country })
  }
  cache.set(density, points)
  return points
}
