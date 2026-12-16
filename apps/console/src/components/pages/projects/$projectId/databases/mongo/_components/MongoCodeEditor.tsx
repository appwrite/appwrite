import { useCallback, useEffect, useRef, useState } from 'react'
import type * as Monaco from 'monaco-editor'
import type { editor } from 'monaco-editor'
import {
  CodeEditor,
  type CodeEditorProps,
} from '@/components/global/shared/CodeEditor'
import { configureBundledMonaco } from '@/lib/monaco-bundle'
import {
  MONGOSH_LANGUAGE_ID,
  clearMongoshContext,
  registerMongoshLanguage,
  setMongoshContext,
  setMongoshParseError,
} from '@/lib/mongo/monaco'
import { ShellParseError } from '@/lib/mongo/ejson'
import { cn } from '@/lib/utils'

let languageReady = false

function useMongoshLanguage(): boolean {
  const [ready, setReady] = useState(languageReady)
  useEffect(() => {
    if (ready) return
    let active = true
    void configureBundledMonaco()
      .then(() => import('monaco-editor'))
      .then((monaco) => {
        registerMongoshLanguage(monaco)
        languageReady = true
        if (active) setReady(true)
      })
    return () => {
      active = false
    }
  }, [ready])
  return ready
}

export type MongoCodeEditorProps = Omit<
  CodeEditorProps,
  'language' | 'onEditorMount'
> & {
  /** Parse the text and throw `ShellParseError` to underline the problem. */
  validate?: (text: string) => void
  /** Field paths for completion. */
  fields?: string[]
  /** Collection names for `db.` completion in the shell. */
  collections?: string[]
  /** Cmd/Ctrl+Enter. */
  onSubmit?: () => void
  onEditorMount?: (
    instance: editor.IStandaloneCodeEditor,
    monaco: typeof Monaco,
  ) => void
}

/** Monaco with mongosh highlighting, completion and parse errors. */
export function MongoCodeEditor({
  validate,
  fields,
  collections,
  onSubmit,
  onEditorMount,
  onChange,
  value,
  height,
  className,
  ...props
}: MongoCodeEditorProps) {
  const ready = useMongoshLanguage()
  const editorRef = useRef<editor.IStandaloneCodeEditor | null>(null)
  const monacoRef = useRef<typeof Monaco | null>(null)
  const validateRef = useRef(validate)
  validateRef.current = validate
  const submitRef = useRef(onSubmit)
  submitRef.current = onSubmit

  const runValidation = useCallback((text: string) => {
    const instance = editorRef.current
    const monaco = monacoRef.current
    const model = instance?.getModel()
    if (!monaco || !model) return
    if (!validateRef.current || !text.trim()) {
      setMongoshParseError(monaco, model, null)
      return
    }
    try {
      validateRef.current(text)
      setMongoshParseError(monaco, model, null)
    } catch (error) {
      setMongoshParseError(
        monaco,
        model,
        error instanceof ShellParseError ? error : null,
      )
    }
  }, [])

  useEffect(() => {
    const model = editorRef.current?.getModel()
    if (!model) return
    setMongoshContext(model, { fields, collections })
  }, [fields, collections])

  useEffect(() => {
    runValidation(value)
  }, [runValidation, value])

  useEffect(() => {
    return () => {
      const model = editorRef.current?.getModel()
      if (model) clearMongoshContext(model)
    }
  }, [])

  const handleMount = useCallback(
    (instance: editor.IStandaloneCodeEditor, monaco: typeof Monaco) => {
      editorRef.current = instance
      monacoRef.current = monaco
      const model = instance.getModel()
      if (model) {
        setMongoshContext(model, { fields, collections })
      }
      instance.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => {
        submitRef.current?.()
      })
      runValidation(instance.getValue())
      onEditorMount?.(instance, monaco)
    },
    // The editor calls this once, when it mounts; the effects above keep the
    // context current after that.
    [collections, fields, onEditorMount, runValidation],
  )

  if (!ready) {
    return (
      <div
        className={cn(
          'rounded-lg border border-border bg-background',
          className,
        )}
        style={{ height: typeof height === 'number' ? `${height}px` : height }}
      />
    )
  }

  return (
    <CodeEditor
      {...props}
      value={value}
      onChange={onChange}
      height={height}
      className={className}
      language={MONGOSH_LANGUAGE_ID}
      onEditorMount={handleMount}
    />
  )
}

/**
 * A query bar field: one line that grows with its content, Enter submits and
 * Shift+Enter adds a line.
 */
export function MongoQueryInput({
  value,
  onChange,
  onSubmit,
  validate,
  fields,
  placeholder,
  ariaLabel,
  maxLines = 8,
  className,
}: {
  value: string
  onChange: (value: string) => void
  onSubmit?: () => void
  validate?: (text: string) => void
  fields?: string[]
  placeholder?: string
  ariaLabel?: string
  maxLines?: number
  className?: string
}) {
  const lineHeight = 20
  const padding = 6
  const [height, setHeight] = useState(lineHeight + padding * 2)
  const submitRef = useRef(onSubmit)
  submitRef.current = onSubmit
  const [empty, setEmpty] = useState(!value)

  useEffect(() => {
    setEmpty(!value)
  }, [value])

  const handleMount = useCallback(
    (instance: editor.IStandaloneCodeEditor, monaco: typeof Monaco) => {
      instance.updateOptions({
        lineNumbers: 'off',
        glyphMargin: false,
        folding: false,
        lineDecorationsWidth: 8,
        lineNumbersMinChars: 0,
        lineHeight,
        padding: { top: padding, bottom: padding },
        scrollbar: {
          vertical: 'hidden',
          horizontal: 'hidden',
          useShadows: false,
          alwaysConsumeMouseWheel: false,
        },
        overviewRulerLanes: 0,
        overviewRulerBorder: false,
        hideCursorInOverviewRuler: true,
        renderLineHighlight: 'none',
        scrollBeyondLastLine: false,
        wordWrap: 'on',
        contextmenu: false,
        stickyScroll: { enabled: false },
        guides: { indentation: false },
      })
      const resize = () => {
        const lines = Math.min(
          maxLines,
          Math.max(1, instance.getModel()?.getLineCount() ?? 1),
        )
        const content = Math.min(
          instance.getContentHeight(),
          lines * lineHeight + padding * 2,
        )
        setHeight(Math.max(lineHeight + padding * 2, content))
      }
      instance.onDidContentSizeChange(resize)
      resize()
      instance.addCommand(
        monaco.KeyCode.Enter,
        () => submitRef.current?.(),
        '!suggestWidgetVisible',
      )
    },
    [maxLines],
  )

  // Code reads left to right in every language, so the placeholder sits where
  // typing starts.
  return (
    <div dir="ltr" className={cn('relative min-w-0', className)}>
      <MongoCodeEditor
        value={value}
        onChange={(next) => {
          setEmpty(!next)
          onChange(next)
        }}
        validate={validate}
        fields={fields}
        onSubmit={onSubmit}
        height={height}
        ariaLabel={ariaLabel}
        lineNumbers="off"
        highlightMatches={false}
        className="rounded-md [&_.monaco-editor]:rounded-md"
        onEditorMount={handleMount}
      />
      {empty && placeholder ? (
        <span className="pointer-events-none absolute inset-y-0 start-2 flex items-center font-mono text-[13px] text-muted-foreground/70">
          {placeholder}
        </span>
      ) : null}
    </div>
  )
}
