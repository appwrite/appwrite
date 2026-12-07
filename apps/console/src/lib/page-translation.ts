/**
 * Keeps the console working while a browser translates the page.
 *
 * Chrome's translator (and extensions like it) swaps each text node React
 * rendered for `<font>` elements holding the translation. React still holds
 * the original node, so its next `removeChild` or `insertBefore` names a node
 * that is no longer a child of the parent, the DOM throws, and the route
 * falls back to its error page. The console ships only a few languages, so
 * translation is how many people read it.
 *
 * Both calls are made to tolerate the moved node instead: a removal of a node
 * already gone does nothing, and an insertion lands before the element that
 * now holds the reference node, or at the end when it is gone.
 */
if (typeof Node === 'function' && Node.prototype) {
  const removeChild = Node.prototype.removeChild
  Node.prototype.removeChild = function <T extends Node>(this: Node, child: T): T {
    if (child.parentNode !== this) {
      return child
    }
    return removeChild.call(this, child) as T
  }

  const insertBefore = Node.prototype.insertBefore
  Node.prototype.insertBefore = function <T extends Node>(
    this: Node,
    node: T,
    reference: Node | null,
  ): T {
    if (reference && reference.parentNode !== this) {
      let holder: Node | null = reference
      while (holder && holder.parentNode !== this) {
        holder = holder.parentNode
      }
      return insertBefore.call(this, node, holder) as T
    }
    return insertBefore.call(this, node, reference) as T
  }
}
