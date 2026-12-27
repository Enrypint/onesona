/** Shows something as a page does, until the player goes to another one. */
export function page<T, Seen>(ask: () => T, look: (asked: T) => Seen) {
  const page = { seen: undefined as Seen | undefined, leave: () => {} };
  page.leave = $effect.root(() => {
    const asked = $derived(ask());
    $effect(() => void (page.seen = look(asked)));
  });
  return page;
}
