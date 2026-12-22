/* global AbortController, setTimeout */

const connected = new WeakSet();

function requestClose(returnValue) {
  if (!this.open) return;
  const { Event } = this.ownerDocument.defaultView;
  if (this.dispatchEvent(new Event('cancel', { cancelable: true }))) this.close(returnValue);
}

/** Safari does not focus clicked buttons, which would leave nothing to return focus to. */
function focusOpener(dialog, signal) {
  const doc = dialog.ownerDocument;
  let opener;
  doc.addEventListener(
    'click',
    ({ target }) => {
      opener = target.closest?.('button');
      setTimeout(() => (opener = undefined));
    },
    { capture: true, signal },
  );
  dialog.addEventListener(
    'beforetoggle',
    ({ newState }) => {
      if (newState === 'open' && opener && doc.activeElement?.contains(opener)) {
        opener.focus({ preventScroll: true });
      }
    },
    { signal },
  );
}

function closeFromBackdrop(dialog, signal) {
  let pressed = false;

  function onBackdrop({ target, clientX: x, clientY: y }) {
    const { left, right, top, bottom } = dialog.getBoundingClientRect();
    return target === dialog && (x < left || x > right || y < top || y > bottom);
  }

  const on = (type, handler) => dialog.addEventListener(type, handler, { signal });
  on('pointerdown', (event) => {
    pressed = onBackdrop(event);
  });
  // Closing on click rather than pointerup keeps the tap from reaching the page underneath.
  on('click', (event) => {
    const close = pressed && onBackdrop(event) && dialog.getAttribute('closedby') === 'any';
    pressed = false;
    if (close) dialog.requestClose();
  });
  on('keydown', (event) => {
    if (event.key === 'Escape' && dialog.getAttribute('closedby') === 'none') {
      event.preventDefault();
    }
  });
}

/** Close the same way in every browser: `requestClose()`, `closedby` and focus on the opener. */
export function connectDialog(dialog) {
  if (connected.has(dialog)) return () => {};
  connected.add(dialog);
  const listeners = new AbortController();
  dialog.requestClose ??= requestClose;
  focusOpener(dialog, listeners.signal);
  if (!('closedBy' in dialog)) closeFromBackdrop(dialog, listeners.signal);
  return () => {
    listeners.abort();
    connected.delete(dialog);
  };
}
