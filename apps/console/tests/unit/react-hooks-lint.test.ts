import { expect, test } from 'bun:test'
import { ESLint } from 'eslint'

const eslint = new ESLint()

test.each([
  'src/components/global/shared/Example.tsx',
  'src/components/ui/example.tsx',
  'src/hooks/use-example.ts',
  'scripts/example.ts',
])('enforces hook order and effect dependencies in %s', async (filePath) => {
  const [result] = await eslint.lintText(
    `import { useEffect } from 'react'
     export function Example({ visible, label }) {
       if (!visible) return null
       useEffect(() => {
         document.title = label
       }, [])
       return null
     }`,
    { filePath },
  )

  const errors = result.messages
    .filter((message) => message.severity === 2)
    .map((message) => message.ruleId)
  expect(errors).toContain('react-hooks/rules-of-hooks')
  expect(errors).toContain('react-hooks/exhaustive-deps')
})

test('an inline directive cannot hide a missing dependency', async () => {
  const [result] = await eslint.lintText(
    `/* eslint-disable react-hooks/exhaustive-deps */
     import { useEffect } from 'react'
     export function useTitle(title: string) {
       useEffect(() => { document.title = title }, [])
     }`,
    { filePath: 'src/hooks/use-title.ts' },
  )

  expect(result.messages).toContainEqual(
    expect.objectContaining({
      ruleId: 'react-hooks/exhaustive-deps',
      severity: 2,
    }),
  )
})
