import handler, { createServerEntry } from '@tanstack/react-start/server-entry'

// Appwrite Sites ships only the files @vercel/nft traces from this entry, and nft
// resolves package exports with Node's conditions. Bun, which runs the server,
// resolves `react-dom/server` through its `bun` condition to server.bun.js, so the
// trace would leave out the file React loads at runtime. Naming the Bun build here
// makes the tracer ship it; under Bun it is the same module React already uses.
if (typeof Bun !== 'undefined') {
  void import('react-dom/server.bun')
}

export default createServerEntry({ fetch: handler.fetch })
