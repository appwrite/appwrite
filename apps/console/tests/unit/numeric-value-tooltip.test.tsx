import { afterAll, afterEach, expect, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { formatColumnNumericDisplay } from '../../src/lib/utils/database-columns'

GlobalRegistrator.register()
const { cleanup, render } = await import('@testing-library/react')
const { NumericValueTooltip } = await import(
  '../../src/components/global/shared/NumericValueTooltip'
)

afterEach(() => cleanup())
afterAll(async () => {
  await GlobalRegistrator.unregister()
})

function bigintDisplay(value: bigint) {
  const display = formatColumnNumericDisplay(value, 'bigint')
  if (!display) throw new Error('Expected a bigint display')
  return display
}

const short = bigintDisplay(12n)
const long = bigintDisplay(9007199254740991n)

test('a reused numeric cell can gain a popover', () => {
  const { container, rerender } = render(
    <NumericValueTooltip display={short} />,
  )
  expect(container.textContent).toBe('12')
  expect(container.querySelector('[aria-haspopup]')).toBeNull()

  rerender(<NumericValueTooltip display={long} />)
  expect(container.querySelector('[aria-haspopup]')?.textContent).toBe(
    long.label,
  )
})

test('a reused numeric cell can lose its popover', () => {
  const { container, rerender } = render(<NumericValueTooltip display={long} />)
  expect(container.querySelector('[aria-haspopup]')?.textContent).toBe(
    long.label,
  )

  rerender(<NumericValueTooltip display={short} />)
  expect(container.textContent).toBe('12')
  expect(container.querySelector('[aria-haspopup]')).toBeNull()
})
