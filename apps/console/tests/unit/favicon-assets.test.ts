import { describe, expect, test } from 'bun:test'
import fs from 'node:fs'
import path from 'node:path'
import sharp from 'sharp'
import { FAVICON_MAP, variantFromPathname } from '@/lib/favicon'

const PUBLIC_DIR = path.resolve(import.meta.dir, '../../public')

describe('favicon and manifest assets', () => {
  test('points default favicon variant to dedicated padded favicon.svg', () => {
    expect(FAVICON_MAP.default).toBe('/favicon.svg')
    expect(variantFromPathname('/favicon.svg')).toBe('default')
  })

  test('publishes valid Appwrite web app manifest with square PNG icons', () => {
    const manifest = JSON.parse(
      fs.readFileSync(path.join(PUBLIC_DIR, 'manifest.json'), 'utf8'),
    ) as {
      name: string
      short_name: string
      start_url: string
      theme_color: string
      background_color: string
      icons: Array<{
        src: string
        sizes: string
        type: string
        purpose?: string
      }>
    }

    expect(manifest.name).toBe('Appwrite')
    expect(manifest.short_name).toBe('Appwrite')
    expect(manifest.start_url).toBe('/')
    expect(manifest.theme_color).toBe('#FD366E')
    expect(manifest.background_color).toBe('#FFFFFF')

    const srcs = manifest.icons.map((icon) => icon.src)
    expect(srcs).toContain('/icon-192.png')
    expect(srcs).toContain('/icon-512.png')

    for (const icon of manifest.icons) {
      expect(icon.type).toBe('image/png')
      expect(
        fs.existsSync(path.join(PUBLIC_DIR, icon.src.replace(/^\//, ''))),
      ).toBe(true)
    }
  })

  test('keeps SVG logomarks and favicon unclipped in square viewBoxes', () => {
    for (const filename of ['logo.svg', 'logo-theme.svg', 'favicon.svg']) {
      const svg = fs.readFileSync(path.join(PUBLIC_DIR, filename), 'utf8')
      expect(svg).not.toContain('viewBox="0 0 24 24"')
      expect(svg).toContain('M111.1 73.4729')
    }
  })

  test('provides properly sized favicon and opaque touch/PWA PNGs', async () => {
    const expected: Array<{
      file: string
      width: number
      height: number
      opaque: boolean
    }> = [
      { file: 'favicon-48x48.png', width: 48, height: 48, opaque: false },
      { file: 'favicon-96x96.png', width: 96, height: 96, opaque: false },
      { file: 'apple-touch-icon.png', width: 180, height: 180, opaque: true },
      { file: 'icon-192.png', width: 192, height: 192, opaque: true },
      { file: 'icon-512.png', width: 512, height: 512, opaque: true },
    ]

    for (const spec of expected) {
      const meta = await sharp(path.join(PUBLIC_DIR, spec.file)).metadata()
      expect(meta.width).toBe(spec.width)
      expect(meta.height).toBe(spec.height)
      if (spec.opaque) {
        expect(meta.hasAlpha).toBe(false)
      }
    }
  })
})
