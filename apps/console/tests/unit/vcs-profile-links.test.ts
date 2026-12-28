import { describe, expect, test } from 'bun:test'
import {
  getProviderProfileUrls,
  getProviderRepositoryUrl,
} from '@/lib/vcs/providers'

describe('Author profile links', () => {
  test('GitHub links users and apps, with avatars for users only', () => {
    const urls = getProviderProfileUrls({ provider: 'github' })!

    expect(urls.label).toBe('GitHub')
    expect(urls.profile('octocat')).toBe('https://github.com/octocat')
    expect(urls.avatar('octocat')).toBe(
      'https://github.com/octocat.png?size=48',
    )
    expect(urls.profile('renovate[bot]')).toBe(
      'https://github.com/apps/renovate',
    )
    expect(urls.avatar('renovate[bot]')).toBeNull()
  })

  test('GitLab links profiles on the self-hosted host the installation names', () => {
    const urls = getProviderProfileUrls({
      provider: 'gitlab',
      organization: 'acme',
      organizationUrl: 'https://example.com/gitlab/acme',
    })!

    expect(urls.profile('jane')).toBe('https://example.com/gitlab/jane')
    expect(urls.avatar('jane')).toBeNull()
  })

  test('GitLab falls back to gitlab.com', () => {
    const urls = getProviderProfileUrls({ provider: 'gitlab' })!

    expect(urls.profile('jane')).toBe('https://gitlab.com/jane')
  })

  test('Gitea links profiles and avatars on its instance, and has none without one', () => {
    const urls = getProviderProfileUrls({
      provider: 'gitea',
      organization: 'acme',
      organizationUrl: 'https://git.example.com/acme',
    })!

    expect(urls.profile('jane')).toBe('https://git.example.com/jane')
    expect(urls.avatar('jane')).toBe(
      'https://git.example.com/user/avatar/jane/48',
    )
    expect(getProviderProfileUrls({ provider: 'gitea' })).toBeNull()
  })

  test('Bitbucket and Origin name authors without profile links', () => {
    for (const provider of ['bitbucket', 'origin']) {
      const urls = getProviderProfileUrls({ provider })!

      expect(urls.profile('jane')).toBeNull()
      expect(urls.avatar('jane')).toBeNull()
    }
  })

  test('An unknown provider has no profiles', () => {
    expect(getProviderProfileUrls({ provider: 'svn' })).toBeNull()
  })
})

describe('Repository links', () => {
  test('Self-hosted GitLab, Gitea and Bitbucket use the installation host', () => {
    for (const provider of ['gitlab', 'gitea', 'bitbucket']) {
      expect(
        getProviderRepositoryUrl({
          provider,
          organization: 'acme',
          repositoryName: 'api',
          organizationUrl: 'https://git.example.com/acme',
        }),
      ).toBe('https://git.example.com/acme/api')
    }
  })

  test('Public hosts are the fallback, and Gitea has none', () => {
    const repository = { organization: 'acme', repositoryName: 'api' }

    expect(
      getProviderRepositoryUrl({ ...repository, provider: 'github' }),
    ).toBe('https://github.com/acme/api')
    expect(
      getProviderRepositoryUrl({ ...repository, provider: 'gitlab' }),
    ).toBe('https://gitlab.com/acme/api')
    expect(
      getProviderRepositoryUrl({ ...repository, provider: 'bitbucket' }),
    ).toBe('https://bitbucket.org/acme/api')
    expect(
      getProviderRepositoryUrl({ ...repository, provider: 'gitea' }),
    ).toBeNull()
  })
})

describe('Self-hosted hosts', () => {
  test('An empty organizationUrl means no host, not the public one', () => {
    expect(
      getProviderProfileUrls({ provider: 'gitlab', organizationUrl: '' }),
    ).toBeNull()
    expect(
      getProviderRepositoryUrl({
        provider: 'bitbucket',
        organizationUrl: '',
        organization: 'acme',
        repositoryName: 'api',
      }),
    ).toBeNull()
  })

  test('The instance path survives a repository owned by another namespace', () => {
    expect(
      getProviderRepositoryUrl({
        provider: 'gitlab',
        organizationUrl: 'https://example.com/gitlab/jane',
        installationOrganization: 'jane',
        organization: 'acme',
        repositoryName: 'api',
      }),
    ).toBe('https://example.com/gitlab/acme/api')
  })
})
