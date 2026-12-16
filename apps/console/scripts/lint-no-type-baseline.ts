import { readdirSync } from 'node:fs'

if (
  readdirSync(new URL('../', import.meta.url)).includes('types-baseline.json')
) {
  console.error(
    'Remove types-baseline.json and fix the errors reported by bun run check.',
  )
  process.exit(1)
}
