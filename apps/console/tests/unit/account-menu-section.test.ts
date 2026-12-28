import { describe, expect, test } from 'bun:test'
import {
  getAccountMenuLinks,
  getActiveAccountMenuSection,
} from '@/lib/account-menu-section'

describe('account menu section', () => {
  test('matches the marketing home page', () => {
    expect(getActiveAccountMenuSection('/')).toBe('home')
    expect(getActiveAccountMenuSection('/home')).toBe('home')
    expect(getActiveAccountMenuSection('/home/')).toBe('home')
    expect(getActiveAccountMenuSection('/home#pricing')).toBe('home')
  })

  test('matches docs pages and their children', () => {
    expect(getActiveAccountMenuSection('/docs')).toBe('docs')
    expect(getActiveAccountMenuSection('/docs/quick-starts/react')).toBe('docs')
    expect(getActiveAccountMenuSection('/docs/references?platform=web')).toBe(
      'docs',
    )
  })

  test('matches changelog pages and their children', () => {
    expect(getActiveAccountMenuSection('/changelog')).toBe('changelog')
    expect(getActiveAccountMenuSection('/changelog/entry/some-entry')).toBe(
      'changelog',
    )
  })

  test('leaves console and unrelated marketing pages unmatched', () => {
    expect(getActiveAccountMenuSection('/console')).toBeNull()
    expect(getActiveAccountMenuSection('/organizations/abc')).toBeNull()
    expect(getActiveAccountMenuSection('/account')).toBeNull()
    expect(getActiveAccountMenuSection('/pricing')).toBeNull()
  })

  test('does not match paths that merely share a prefix', () => {
    expect(getActiveAccountMenuSection('/docs-team')).toBeNull()
    expect(getActiveAccountMenuSection('/homepage')).toBeNull()
    expect(getActiveAccountMenuSection('/changelog.md')).toBeNull()
  })
})

describe('account menu links', () => {
  test('the marketing home offers docs and the changelog, not itself', () => {
    expect(getAccountMenuLinks('/home')).toEqual(['docs', 'changelog'])
  })

  test('docs offers home and the changelog, not itself', () => {
    expect(getAccountMenuLinks('/docs/quick-starts/react')).toEqual([
      'home',
      'changelog',
    ])
  })

  test('the changelog offers home and docs, not itself', () => {
    expect(getAccountMenuLinks('/changelog')).toEqual(['home', 'docs'])
  })

  test('console and other pages keep every destination', () => {
    expect(getAccountMenuLinks('/organizations/abc')).toEqual([
      'home',
      'docs',
      'changelog',
    ])
    expect(getAccountMenuLinks('/pricing')).toEqual([
      'home',
      'docs',
      'changelog',
    ])
  })
})
