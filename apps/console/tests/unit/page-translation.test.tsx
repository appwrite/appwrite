import { afterAll, afterEach, describe, expect, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { createElement } from 'react'

GlobalRegistrator.register()
const { cleanup, render } = await import('@testing-library/react')

// The guard replaces two methods on the shared Node prototype; the originals
// go back once this file is done, so no other test runs with it.
const removeChild = Node.prototype.removeChild
const insertBefore = Node.prototype.insertBefore
await import('../../src/lib/page-translation')

afterEach(() => cleanup())

afterAll(async () => {
  Node.prototype.removeChild = removeChild
  Node.prototype.insertBefore = insertBefore
  await GlobalRegistrator.unregister()
})

/**
 * Does to `root` what Chrome's translator does: each text node is replaced by
 * `<font><font>translation</font></font>`, out of React's sight.
 */
function translate(root: Element) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  const nodes: Text[] = []
  while (walker.nextNode()) nodes.push(walker.currentNode as Text)
  for (const node of nodes) {
    const outer = document.createElement('font')
    const inner = document.createElement('font')
    inner.textContent = `[es] ${node.nodeValue}`
    outer.appendChild(inner)
    node.parentNode?.replaceChild(outer, node)
  }
}

function Line(props: { first: boolean; second: boolean }) {
  return createElement(
    'p',
    null,
    props.first ? createElement('b', null, 'First') : null,
    props.second ? 'Second' : null,
  )
}

describe('a translated page', () => {
  test('removes text the translator replaced without throwing', () => {
    const { container, rerender } = render(
      createElement(Line, { first: false, second: true }),
    )
    translate(container)

    rerender(createElement(Line, { first: false, second: false }))

    expect(container.querySelector('p')).not.toBeNull()
  })

  test('inserts next to text the translator replaced, at the end', () => {
    const { container, rerender } = render(
      createElement(Line, { first: false, second: true }),
    )
    translate(container)

    rerender(createElement(Line, { first: true, second: true }))

    // The replaced node left no position behind, so the new one goes last.
    expect(container.querySelector('p')?.textContent).toBe('[es] SecondFirst')
  })

  test('inserts before text an extension wrapped, in place', () => {
    const { container, rerender } = render(
      createElement(Line, { first: false, second: true }),
    )
    const paragraph = container.querySelector('p') as HTMLParagraphElement
    const text = paragraph.firstChild as Text
    const wrapper = document.createElement('span')
    paragraph.replaceChild(wrapper, text)
    wrapper.appendChild(text)

    rerender(createElement(Line, { first: true, second: true }))

    expect(paragraph.textContent).toBe('FirstSecond')
  })
})
