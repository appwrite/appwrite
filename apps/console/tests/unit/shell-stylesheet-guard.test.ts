import { afterAll, afterEach, describe, expect, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'

GlobalRegistrator.register()
const { reconcileShellStylesheets } = await import(
  '../../src/styles/shell-stylesheet-guard'
)

function addShellStyle(shell: 'console' | 'marketing'): HTMLStyleElement {
  const style = document.createElement('style')
  style.textContent = `[data-appwrite-css="${shell}"] { --appwrite-style-shell: ${shell}; } .w-full { width: 100%; }`
  document.head.appendChild(style)
  return style
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

afterEach(() => {
  document.head.innerHTML = ''
})

afterAll(async () => {
  await GlobalRegistrator.unregister()
})

describe('reconcileShellStylesheets', () => {
  test('disables the marketing sheet when the Console sheet is present', () => {
    const consoleStyle = addShellStyle('console')
    const marketingStyle = addShellStyle('marketing')

    reconcileShellStylesheets()

    expect(consoleStyle.sheet?.disabled).toBe(false)
    expect(marketingStyle.sheet?.disabled).toBe(true)
  })

  test('disables a marketing sheet a route preload adds later', async () => {
    const consoleStyle = addShellStyle('console')
    reconcileShellStylesheets()

    const marketingStyle = addShellStyle('marketing')
    await settle()

    expect(consoleStyle.sheet?.disabled).toBe(false)
    expect(marketingStyle.sheet?.disabled).toBe(true)
  })

  test('keeps the marketing sheet on public pages without the Console sheet', async () => {
    reconcileShellStylesheets()

    const marketingStyle = addShellStyle('marketing')
    await settle()

    expect(marketingStyle.sheet?.disabled).toBe(false)
  })
})
