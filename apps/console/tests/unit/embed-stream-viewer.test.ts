import { describe, expect, test } from 'bun:test'
import { embedStreamViewer } from '@/lib/videos/public-playback'

const PUBLIC = { $permissions: ['read("any")'] }
const PRIVATE = { $permissions: ['read("users")'] }

describe('embedStreamViewer', () => {
  describe('without a JWT', () => {
    test('streams a project member their private video in admin mode', () => {
      expect(
        embedStreamViewer({
          jwt: false,
          jwtAccepted: false,
          adminVideo: PRIVATE,
          visitorRead: false,
        }),
      ).toBe('console')
    })

    test('streams a project member a public video as a visitor', () => {
      expect(
        embedStreamViewer({
          jwt: false,
          jwtAccepted: false,
          adminVideo: PUBLIC,
          visitorRead: false,
        }),
      ).toBe('visitor')
    })

    test('streams a guest a public video as a visitor', () => {
      // A guest's admin-mode read succeeds on a public video, with no session.
      expect(
        embedStreamViewer({
          jwt: false,
          jwtAccepted: false,
          adminVideo: PUBLIC,
          visitorRead: false,
        }),
      ).toBe('visitor')
    })

    test('streams a signed-in non-member a public video as a visitor', () => {
      // The admin-mode read is refused; the visitor read plays it.
      expect(
        embedStreamViewer({
          jwt: false,
          jwtAccepted: false,
          adminVideo: null,
          visitorRead: true,
        }),
      ).toBe('visitor')
    })

    test('denies a signed-in non-member a private video', () => {
      expect(
        embedStreamViewer({
          jwt: false,
          jwtAccepted: false,
          adminVideo: null,
          visitorRead: false,
        }),
      ).toBe('denied')
    })

    test('denies a guest a private video', () => {
      expect(
        embedStreamViewer({
          jwt: false,
          jwtAccepted: false,
          adminVideo: undefined,
          visitorRead: false,
        }),
      ).toBe('denied')
    })
  })

  describe('with a JWT', () => {
    test('streams as the user an accepted JWT names', () => {
      expect(
        embedStreamViewer({
          jwt: true,
          jwtAccepted: true,
          adminVideo: null,
          visitorRead: false,
        }),
      ).toBe('jwt')
    })

    test('never uses the Console session once a JWT is given', () => {
      // The admin read cannot stand in for a refused JWT, even for a member.
      expect(
        embedStreamViewer({
          jwt: true,
          jwtAccepted: false,
          adminVideo: PRIVATE,
          visitorRead: false,
        }),
      ).toBe('denied')
    })

    test('falls back to a visitor when the JWT is refused on a public video', () => {
      expect(
        embedStreamViewer({
          jwt: true,
          jwtAccepted: false,
          adminVideo: null,
          visitorRead: true,
        }),
      ).toBe('visitor')
    })

    test('denies a refused JWT on a private video', () => {
      expect(
        embedStreamViewer({
          jwt: true,
          jwtAccepted: false,
          adminVideo: null,
          visitorRead: false,
        }),
      ).toBe('denied')
    })
  })
})
