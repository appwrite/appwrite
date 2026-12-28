import { describe, expect, test } from 'bun:test'
import { urlCarriesCredential } from '@/lib/url-credentials'

describe('urlCarriesCredential', () => {
  test.each([
    'https://cloud.appwrite.io/auth/magic-url?userId=u1&secret=abc',
    'https://cloud.appwrite.io/verify-email?userId=u1&secret=abc',
    'https://cloud.appwrite.io/join?membershipId=m1&userId=u1&secret=abc&teamId=t1',
    'https://cloud.appwrite.io/transfer?secret=abc',
    'https://cloud.appwrite.io/auth/recovery?SECRET=abc',
    'https://cloud.appwrite.io/console#token=abc',
    'https://cloud.appwrite.io/login?redirect=%2Fjoin%3FuserId%3Du1%26secret%3Dabc',
    'https://cloud.appwrite.io/login?redirect=%252Fjoin%253Fsecret%253Dabc',
    'https://cloud.appwrite.io/login?redirect=%2Fjoin%3Fsecret%3Dabc&x=%',
    'https://cloud.appwrite.io/login?redirect=%2Fjoin%3Fsecret%3Dabc%E0%A4',
  ])('finds the credential in %s', (url) => {
    expect(urlCarriesCredential(url)).toBe(true)
  })

  test.each([
    'https://cloud.appwrite.io/organizations/o1',
    'https://cloud.appwrite.io/projects/p1/auth/users?userId=u1',
    'https://cloud.appwrite.io/projects/p1/settings?tab=secrets',
    'https://cloud.appwrite.io/docs/secret-management?mysecret=1',
    'https://cloud.appwrite.io/login?redirect=%2Forganizations%2Fo1',
    'https://cloud.appwrite.io/search?q=%E0%A4%A',
  ])('finds no credential in %s', (url) => {
    expect(urlCarriesCredential(url)).toBe(false)
  })
})
