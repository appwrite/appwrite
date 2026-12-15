// The ESM entry points expose the same constructors as the typed package roots.
declare module 'decimal.js/decimal.mjs' {
  export { default } from 'decimal.js'
}

declare module 'decimal.js-light/decimal.mjs' {
  export { default } from 'decimal.js-light'
}
