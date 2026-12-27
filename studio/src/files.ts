/** Lets the author pick a file that the page reads by itself. */
export function pick(accept: string): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    Object.assign(input, { type: 'file', accept, hidden: true });
    input.onchange = () => (resolve([...input.files!]), input.remove());
    input.oncancel = () => (resolve([]), input.remove());
    document.body.append(input);
    input.click();
  });
}
