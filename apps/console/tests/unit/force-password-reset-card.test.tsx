import { afterAll, afterEach, describe, expect, mock, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import * as actualSonner from 'sonner'
import { createElement, type ReactNode } from 'react'
import { join } from 'node:path'
import * as actualCheckbox from '../../src/components/ui/checkbox.tsx'
import * as actualDialog from '../../src/components/ui/dialog.tsx'
import * as actualUserHooks from '../../src/lib/react-query/hooks/users.ts'

GlobalRegistrator.register()
const { cleanup, fireEvent, render, waitFor } = await import(
  '@testing-library/react'
)

const consoleRoot = join(import.meta.dir, '../..')
const userHooksPath = join(consoleRoot, 'src/lib/react-query/hooks/users.ts')
const dialogPath = join(consoleRoot, 'src/components/ui/dialog.tsx')
const checkboxPath = join(consoleRoot, 'src/components/ui/checkbox.tsx')
const cardPath = join(
  consoleRoot,
  'src/components/pages/projects/$projectId/auth/users/_components/ForcePasswordResetCard.tsx',
)
// Copy the real modules now: the namespace imports are live and point at the mocks once they are set.
const realUserHooks = { ...actualUserHooks }
const realSonner = { ...actualSonner }
const realDialog = { ...actualDialog }
const realCheckbox = { ...actualCheckbox }

let calls: string[] = []
let failing: string | null = null

const mutation = (name: string) => () => ({
  isPending: false,
  mutateAsync: async () => {
    calls.push(name)
    if (failing === name) throw new Error(`${name} failed`)
  },
})

mock.module(userHooksPath, () => ({
  ...realUserHooks,
  useDeleteUserPassword: mutation('password'),
  useDeleteAllUserSessions: mutation('sessions'),
}))
// Radix renders no dialog if it first loaded without a DOM, which depends on the files run before
// this one, so plain elements stand in for it.
const part = ({ children }: { children?: ReactNode }) =>
  createElement('div', null, children)
mock.module(dialogPath, () => ({
  ...realDialog,
  Dialog: ({ open, children }: { open?: boolean; children?: ReactNode }) =>
    open ? createElement('div', { role: 'dialog' }, children) : null,
  DialogContent: part,
  DialogHeader: part,
  DialogTitle: part,
  DialogDescription: part,
}))
mock.module(checkboxPath, () => ({
  ...realCheckbox,
  Checkbox: ({
    checked,
    onCheckedChange,
  }: {
    checked: boolean
    onCheckedChange: (checked: boolean) => void
  }) =>
    createElement('button', {
      role: 'checkbox',
      'aria-checked': checked,
      onClick: () => onCheckedChange(!checked),
    }),
}))
mock.module('sonner', () => ({
  ...realSonner,
  toast: {
    success: (message: string) => calls.push(`success: ${message}`),
    error: (message: string) => calls.push(`error: ${message}`),
  },
}))

afterAll(async () => {
  cleanup()
  mock.restore()
  // mock.restore leaves module mocks in place
  mock.module(userHooksPath, () => realUserHooks)
  mock.module('sonner', () => realSonner)
  mock.module(dialogPath, () => realDialog)
  mock.module(checkboxPath, () => realCheckbox)
  await GlobalRegistrator.unregister()
})

afterEach(() => {
  cleanup()
  calls = []
  failing = null
})

async function openDialog() {
  const { ForcePasswordResetCard } = await import(cardPath)
  const view = render(
    createElement(ForcePasswordResetCard, {
      projectId: 'project1',
      userId: 'user1',
    }),
  )
  fireEvent.click(view.getByText('Reset password'))
  await view.findByRole('dialog')
  const confirm = () => {
    const buttons = view.getAllByText('Reset password')
    fireEvent.click(buttons[buttons.length - 1])
  }
  return { view, confirm }
}

describe('ForcePasswordResetCard', () => {
  test('signs the user out by default, after the password reset', async () => {
    const { view, confirm } = await openDialog()
    expect(view.getByRole('checkbox').getAttribute('aria-checked')).toBe('true')
    expect(calls).toEqual([])
    confirm()

    await waitFor(() => expect(view.queryByRole('dialog')).toBeNull())
    expect(calls).toEqual([
      'password',
      'sessions',
      'success: The user was signed out and must now reset their password.',
    ])
  })

  test('keeps the sessions when the checkbox is cleared', async () => {
    const { view, confirm } = await openDialog()
    fireEvent.click(view.getByRole('checkbox'))
    confirm()

    await waitFor(() => expect(view.queryByRole('dialog')).toBeNull())
    expect(calls).toEqual([
      'password',
      'success: The user must now reset their password.',
    ])
  })

  test('does not sign the user out when the password reset fails', async () => {
    failing = 'password'
    const { view, confirm } = await openDialog()
    confirm()

    await waitFor(() =>
      expect(calls).toEqual(['password', 'error: password failed']),
    )
    expect(view.queryByRole('dialog')).toBeTruthy()
  })

  test('says so and stays open when only the sign-out fails', async () => {
    failing = 'sessions'
    const { view, confirm } = await openDialog()
    confirm()

    await waitFor(() =>
      expect(calls).toEqual([
        'password',
        'sessions',
        'error: The user must now reset their password, but could not be signed out. Try again.',
      ]),
    )
    expect(view.queryByRole('dialog')).toBeTruthy()
  })
})
