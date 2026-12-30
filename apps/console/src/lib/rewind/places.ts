type Point = [latitude: number, longitude: number]

/** Public locations of the Appwrite Cloud data centers. */
const REGIONS: Record<string, { city: string; at: Point }> = {
  fra: { city: 'Frankfurt', at: [50.11, 8.68] },
  nyc: { city: 'New York', at: [40.71, -74.01] },
  sfo: { city: 'San Francisco', at: [37.77, -122.42] },
  sgp: { city: 'Singapore', at: [1.35, 103.82] },
  syd: { city: 'Sydney', at: [-33.87, 151.21] },
  tor: { city: 'Toronto', at: [43.65, -79.38] },
}

export const REGION_IDS = Object.keys(REGIONS)

export function getRegion(id: string | null | undefined) {
  return (id && REGIONS[id]) || null
}

const RADIANS = Math.PI / 180

/** Kilometers along the surface of the earth. */
export function distanceBetween([latA, lngA]: Point, [latB, lngB]: Point) {
  const lat = Math.sin(((latB - latA) * RADIANS) / 2)
  const lng = Math.sin(((lngB - lngA) * RADIANS) / 2)
  const h =
    lat * lat + Math.cos(latA * RADIANS) * Math.cos(latB * RADIANS) * lng * lng
  return 12_742 * Math.asin(Math.sqrt(h))
}

const MILES = new Set(['US', 'GB'])

/** Two leading digits are as exact as an IP location gets. */
export function formatDistance(
  kilometers: number,
  country: string,
  language: string,
): string {
  const inMiles = MILES.has(country)
  return new Intl.NumberFormat(language, {
    style: 'unit',
    unit: inMiles ? 'mile' : 'kilometer',
    unitDisplay: inMiles ? 'long' : 'short',
    maximumSignificantDigits: 2,
  }).format(inMiles ? kilometers * 0.6214 : kilometers)
}
