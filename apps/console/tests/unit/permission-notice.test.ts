import { describe, expect, test } from 'bun:test'
import {
  getPermissionNotice,
  type PermissionActions,
} from '@/lib/permission-notice'
import { heDictionary } from '@/lib/i18n/dictionaries/he'
import { jaDictionary } from '@/lib/i18n/dictionaries/ja'

type Action = keyof PermissionActions

function grant(...actions: Action[]): PermissionActions {
  return {
    create: actions.includes('create'),
    read: actions.includes('read'),
    update: actions.includes('update'),
    delete: actions.includes('delete'),
    write: actions.includes('write'),
    execute: actions.includes('execute'),
  }
}

describe('permission notice', () => {
  test.each(['any', 'guests'])('cautions when %s can change data', (role) => {
    for (const action of ['create', 'update', 'delete', 'write'] as const) {
      expect(getPermissionNotice(role, grant(action))?.level).toBe('caution')
    }
  })

  test.each(['any', 'guests'])(
    'only notes that access is public when %s can read or execute',
    (role) => {
      expect(getPermissionNotice(role, grant('read'))?.level).toBe('public')
      expect(getPermissionNotice(role, grant('execute'))?.level).toBe('public')
    },
  )

  test('describes the widest access when a role holds several actions', () => {
    expect(
      getPermissionNotice('any', grant('create', 'read', 'update', 'delete'))
        ?.message,
    ).toBe('Anyone can update and delete')
    expect(getPermissionNotice('any', grant('create', 'read'))?.message).toBe(
      'Anyone can create',
    )
    expect(getPermissionNotice('any', grant('write'))?.message).toBe(
      'Anyone can update and delete',
    )
  })

  test.each(['users', 'users/verified', 'users/unverified'])(
    'cautions when %s can change data that others created',
    (role) => {
      for (const action of ['update', 'delete', 'write'] as const) {
        expect(getPermissionNotice(role, grant(action))?.level).toBe('caution')
      }
      expect(
        getPermissionNotice(role, grant('create', 'read', 'execute')),
      ).toBeNull()
    },
  )

  test.each(['user:1', 'team:1', 'team:1/owner', 'member:1', 'label:admin'])(
    'says nothing about %s, which names who gets access',
    (role) => {
      expect(
        getPermissionNotice(role, grant('create', 'read', 'update', 'delete')),
      ).toBeNull()
    },
  )

  test('says nothing before any action is granted', () => {
    expect(getPermissionNotice('any', grant())).toBeNull()
    expect(getPermissionNotice('users', grant())).toBeNull()
  })

  test('has a translation for every message', () => {
    const actions: Action[][] = [
      ['create'],
      ['read'],
      ['update'],
      ['delete'],
      ['update', 'delete'],
      ['execute'],
    ]
    for (const role of ['any', 'users', 'users/verified']) {
      for (const action of actions) {
        const notice = getPermissionNotice(role, grant(...action))
        if (!notice) continue
        for (const text of [notice.message, notice.guidance]) {
          expect(heDictionary[text]).toBeString()
          expect(jaDictionary[text]).toBeString()
        }
      }
    }
  })
})
