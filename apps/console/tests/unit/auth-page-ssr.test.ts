import { describe, expect, test } from 'bun:test'
import { isServerRenderedAuthRequest } from '@/lib/auth-page-ssr'

function request(url: string, cookie?: string): Request {
  return new Request(url, cookie ? { headers: { cookie } } : undefined)
}

describe('server-rendered auth pages', () => {
  test('guests get sign-in and sign-up as rendered HTML', () => {
    expect(
      isServerRenderedAuthRequest(request('https://appwrite.io/sign-in')),
    ).toBe(true)
    expect(
      isServerRenderedAuthRequest(request('https://appwrite.io/sign-up')),
    ).toBe(true)
    expect(
      isServerRenderedAuthRequest(
        request('https://appwrite.io/sign-in/?redirect=%2Fconsole'),
      ),
    ).toBe(true)
  })

  test('a session cookie keeps the client shell, so the form never flashes before the redirect', () => {
    expect(
      isServerRenderedAuthRequest(
        request('https://appwrite.io/sign-in', 'a_session_console=abc'),
      ),
    ).toBe(false)
  })

  test('other auth pages keep the client shell', () => {
    for (const path of [
      '/recovery',
      '/mfa',
      '/oauth2/consent',
      '/verify-email',
      '/sign-in/extra',
    ]) {
      expect(
        isServerRenderedAuthRequest(request(`https://appwrite.io${path}`)),
      ).toBe(false)
    }
  })

  test('localhost keeps the client shell because its session is not in a cookie', () => {
    expect(
      isServerRenderedAuthRequest(request('http://localhost:3000/sign-in')),
    ).toBe(false)
    expect(
      isServerRenderedAuthRequest(request('http://127.0.0.1/sign-up')),
    ).toBe(false)
  })
})
