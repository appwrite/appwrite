import { afterAll, afterEach, describe, expect, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { createElement, useState } from 'react'
import type { DatabaseArrayElementType } from '@/lib/database-array-field'
import type { RowCellValue } from '@/lib/database-row-inline-edits'

GlobalRegistrator.register({ url: 'http://localhost/' })
const { cleanup, fireEvent, render } = await import('@testing-library/react')
const { DatabaseArrayFieldEditor } = await import(
  '../../src/components/pages/projects/$projectId/databases/_components/DatabaseArrayFieldEditor.tsx'
)

function Harness({
  initialItems,
  elementType,
  required = false,
  onItemsChange,
}: {
  initialItems: RowCellValue[]
  elementType: DatabaseArrayElementType
  required?: boolean
  onItemsChange?: (items: RowCellValue[]) => void
}) {
  const [items, setItems] = useState<RowCellValue[]>(initialItems)
  return createElement(DatabaseArrayFieldEditor, {
    idPrefix: 'nums',
    items,
    elementType,
    required,
    onChange: (next: RowCellValue[]) => {
      setItems(next)
      onItemsChange?.(next)
    },
  })
}

afterEach(() => cleanup())
afterAll(() => GlobalRegistrator.unregister())

describe('DatabaseArrayFieldEditor', () => {
  test('clearing and retyping an optional integer keeps the input enabled', () => {
    let latest: RowCellValue[] = [12]
    const view = render(
      createElement(Harness, {
        initialItems: [12],
        elementType: 'integer',
        onItemsChange: (next) => {
          latest = next
        },
      }),
    )

    const input = view.getByPlaceholderText('Item 1') as HTMLInputElement
    const nullCheckbox = view.getByLabelText('Null')

    fireEvent.change(input, { target: { value: '' } })
    expect(latest).toEqual([''])
    expect(input.disabled).toBe(false)
    expect(nullCheckbox.getAttribute('aria-checked')).toBe('false')

    fireEvent.change(input, { target: { value: '34' } })
    expect(latest).toEqual([34])
    expect(input.value).toBe('34')
    expect(input.disabled).toBe(false)
  })

  test('clearing and retyping a required integer keeps the input enabled', () => {
    let latest: RowCellValue[] = [12]
    const view = render(
      createElement(Harness, {
        initialItems: [12],
        elementType: 'integer',
        required: true,
        onItemsChange: (next) => {
          latest = next
        },
      }),
    )

    const input = view.getByPlaceholderText('Item 1') as HTMLInputElement

    fireEvent.change(input, { target: { value: '' } })
    expect(latest).toEqual([''])
    expect(input.disabled).toBe(false)

    fireEvent.change(input, { target: { value: '34' } })
    expect(latest).toEqual([34])
    expect(input.value).toBe('34')
    expect(input.disabled).toBe(false)
  })

  test('required numeric item with null value remains editable', () => {
    let latest: RowCellValue[] = [null]
    const view = render(
      createElement(Harness, {
        initialItems: [null],
        elementType: 'integer',
        required: true,
        onItemsChange: (next) => {
          latest = next
        },
      }),
    )

    const input = view.getByPlaceholderText('Item 1') as HTMLInputElement
    expect(input.disabled).toBe(false)

    fireEvent.change(input, { target: { value: '7' } })
    expect(latest).toEqual([7])
  })

  test('nullable bigint item stays editable while entering a negative value', () => {
    let latest: RowCellValue[] = ['']
    const view = render(
      createElement(Harness, {
        initialItems: [''],
        elementType: 'bigint',
        onItemsChange: (next) => {
          latest = next
        },
      }),
    )

    const input = view.getByPlaceholderText('Item 1') as HTMLInputElement
    const nullCheckbox = view.getByLabelText('Null')

    fireEvent.change(input, { target: { value: '-' } })
    expect(latest).toEqual(['-'])
    expect(input.value).toBe('-')
    expect(input.disabled).toBe(false)
    expect(nullCheckbox.getAttribute('aria-checked')).toBe('false')

    fireEvent.change(input, { target: { value: '-42' } })
    expect(latest).toEqual([-42n])
    expect(input.value).toBe('-42')
    expect(input.disabled).toBe(false)
  })

  test('nullable bigint item stays editable on intermediate invalid text', () => {
    let latest: RowCellValue[] = ['']
    const view = render(
      createElement(Harness, {
        initialItems: [''],
        elementType: 'bigint',
        onItemsChange: (next) => {
          latest = next
        },
      }),
    )

    const input = view.getByPlaceholderText('Item 1') as HTMLInputElement
    const nullCheckbox = view.getByLabelText('Null')

    fireEvent.change(input, { target: { value: '12a' } })
    expect(latest).toEqual(['12a'])
    expect(input.value).toBe('12a')
    expect(input.disabled).toBe(false)
    expect(nullCheckbox.getAttribute('aria-checked')).toBe('false')
  })

  test('explicit Null checkbox toggles disabled state for optional numeric items', () => {
    let latest: RowCellValue[] = [12]
    const view = render(
      createElement(Harness, {
        initialItems: [12],
        elementType: 'integer',
        onItemsChange: (next) => {
          latest = next
        },
      }),
    )

    const input = view.getByPlaceholderText('Item 1') as HTMLInputElement
    const nullCheckbox = view.getByLabelText('Null')

    fireEvent.click(nullCheckbox)
    expect(latest).toEqual([null])
    expect(input.disabled).toBe(true)

    fireEvent.click(nullCheckbox)
    expect(latest).toEqual([''])
    expect(input.disabled).toBe(false)
  })
})
