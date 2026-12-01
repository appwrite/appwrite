import { describe, expect, test } from 'bun:test'
import { renderBlogMarkdocHtml } from '@/lib/blog/render-blog-markdoc-html'
import { markdocToMarkdown } from '@/lib/seo/markdoc-to-markdown'

const FILM =
  '{% video project="659868b10fff07726b85" id="6b0ab1165d71ef4b60cf" title="Introducing Appwrite Reviews" /%}'

describe('video tag in blog HTML', () => {
  test('renders an Appwrite Video as a card that names the video to play', () => {
    const html = renderBlogMarkdocHtml(FILM)

    expect(html).toContain('data-blog-video-project="659868b10fff07726b85"')
    expect(html).toContain('data-blog-video-id="6b0ab1165d71ef4b60cf"')
    expect(html).toContain(
      'data-blog-video-title="Introducing Appwrite Reviews"',
    )
    expect(html).toContain('aria-label="Play Introducing Appwrite Reviews"')
    expect(html).not.toContain('<video')
    expect(html).not.toContain('<img')
  })

  test("names the project's region on the card, for the regional host", () => {
    const html = renderBlogMarkdocHtml(
      '{% video project="p1" region="fra" id="v1" title="Demo" /%}',
    )

    expect(html).toContain('data-blog-video-region="fra"')
    expect(renderBlogMarkdocHtml(FILM)).not.toContain('data-blog-video-region')
  })

  test('shows the thumbnail on the card when one is given', () => {
    const html = renderBlogMarkdocHtml(
      '{% video project="p1" id="v1" title="Demo" thumbnail="/images/blog/demo/cover.avif" /%}',
    )

    expect(html).toContain('<img src="/images/blog/demo/cover.avif"')
    expect(html).toContain('data-blog-video-id="v1"')
  })

  test('escapes the title', () => {
    const html = renderBlogMarkdocHtml(
      '{% video project="p1" id="v1" title="A \\"quoted\\" <b>title</b>" /%}',
    )

    expect(html).toContain(
      'data-blog-video-title="A &quot;quoted&quot; &lt;b&gt;title&lt;/b&gt;"',
    )
    expect(html).not.toContain('<b>')
  })

  test('still plays a file in place', () => {
    const html = renderBlogMarkdocHtml(
      '{% video src="/images/docs/zero/ai-demo.mp4" title="Demo" /%}',
    )

    expect(html).toContain(
      '<video src="/images/docs/zero/ai-demo.mp4" controls',
    )
    expect(html).not.toContain('data-blog-video-id')
  })

  test('keeps the YouTube card', () => {
    const html = renderBlogMarkdocHtml(
      '{% youtube id="abc123" title="Talk" /%}',
    )

    expect(html).toContain(
      'data-blog-youtube="https://www.youtube-nocookie.com/embed/abc123" data-blog-youtube-title="Talk"',
    )
    expect(html).toContain(
      '<img src="https://i.ytimg.com/vi/abc123/hqdefault.jpg"',
    )
  })
})

describe('video tag in Markdown exports', () => {
  test('links an Appwrite Video to its public HLS playlist', () => {
    expect(markdocToMarkdown(FILM)).toBe(
      '[Video: Introducing Appwrite Reviews](https://cloud.appwrite.io/v1/videos/6b0ab1165d71ef4b60cf/outputs/hls/master.m3u8?project=659868b10fff07726b85)\n',
    )
  })

  test("links to the regional host when the tag names the project's region", () => {
    expect(
      markdocToMarkdown(
        '{% video project="p1" region="fra" id="v1" title="Demo" /%}',
      ),
    ).toBe(
      '[Video: Demo](https://fra.cloud.appwrite.io/v1/videos/v1/outputs/hls/master.m3u8?project=p1)\n',
    )
  })

  test('escapes brackets in the title', () => {
    expect(
      markdocToMarkdown(
        '{% video project="p1" id="v1" title="Demo [preview]" /%}',
      ),
    ).toBe(
      '[Video: Demo \\[preview\\]](https://cloud.appwrite.io/v1/videos/v1/outputs/hls/master.m3u8?project=p1)\n',
    )
  })

  test('still links a file', () => {
    expect(markdocToMarkdown('{% video src="/demo.mp4" /%}')).toBe(
      '[Video](/demo.mp4)\n',
    )
  })
})
