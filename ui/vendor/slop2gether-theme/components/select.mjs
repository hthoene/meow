import { foldAccents } from './highlight.mjs';
import { positionPopover } from './popover.mjs';

let sequence = 0;

function isLocked(select) {
  return (
    select.getAttribute('aria-readonly') === 'true' ||
    select.getAttribute('aria-disabled') === 'true'
  );
}

function choices(select) {
  return Array.from(select.options).filter(
    (option) => !option.closest('[hidden]') && !option.matches(':disabled'),
  );
}

function renderList(select, list) {
  list.replaceChildren();
  let group;
  for (const option of select.options) {
    if (option.closest('[hidden]')) continue;
    const parent = option.closest('optgroup');
    if (parent && group !== parent) {
      const heading = select.ownerDocument.createElement('span');
      heading.textContent = parent.label;
      heading.setAttribute('aria-hidden', 'true');
      list.append(heading);
    }
    group = parent;
    list.append(optionRow(list, option, parent));
  }
}

function optionRow(list, option, group) {
  const doc = list.ownerDocument;
  const disabled = option.matches(':disabled');
  const reason = disabled && option.dataset.disabledReason?.trim();
  const row = doc.createElement('span');
  row.id = list.id + '-' + option.index;
  row.dataset.index = String(option.index);
  row.setAttribute('role', 'option');
  row.setAttribute('aria-selected', String(option.selected));
  row.setAttribute('aria-disabled', String(disabled));
  if (group || reason) {
    row.setAttribute('aria-label', group ? group.label + ', ' + option.label : option.label);
  }
  if (!reason) {
    row.textContent = option.label;
    return row;
  }

  const label = doc.createElement('span');
  label.textContent = option.label;
  const description = doc.createElement('small');
  description.id = row.id + '-reason';
  description.textContent = reason;
  row.setAttribute('aria-describedby', description.id);
  label.append(description);
  row.append(label);
  return row;
}

function trackList(button, list, close) {
  const doc = button.ownerDocument;
  const win = doc.defaultView;
  const events = new win.AbortController();
  const signal = events.signal;
  function place() {
    if (!button.getClientRects().length) return close();
    list.style.setProperty('--_s2g-trigger-width', button.getBoundingClientRect().width + 'px');
    positionPopover(button, list);
  }
  function outside(event) {
    if (!button.contains(event.target) && !list.contains(event.target)) close();
  }
  const observer = new win.ResizeObserver(place);
  observer.observe(button);
  observer.observe(list);
  doc.addEventListener('pointerdown', outside, { capture: true, signal });
  doc.addEventListener('focusin', outside, { signal });
  doc.addEventListener('scroll', place, { capture: true, signal });
  win.addEventListener('resize', place, { signal });
  win.visualViewport?.addEventListener('resize', place, { signal });
  win.visualViewport?.addEventListener('scroll', place, { signal });
  place();
  return () => {
    observer.disconnect();
    events.abort();
  };
}

function keyboard(select, button, controls, ignoreAccents) {
  const prepare = (text) => (ignoreAccents ? foldAccents(text) : text).toLocaleLowerCase();
  let prefix = '';
  let last = 0;
  button.onkeydown = (event) => {
    if (isLocked(select)) return;
    if (event.ctrlKey || event.metaKey || event.isComposing || event.defaultPrevented) return;
    const { key } = event;
    const { active, move, open, close, choose } = controls;
    const options = choices(select);
    const index = options.indexOf(active());
    let next;
    if (key === 'Escape' || key === 'Tab') {
      if (!open()) return;
      close();
      if (key === 'Tab') return;
      event.stopPropagation();
    } else if (['Enter', ' ', 'F4'].includes(key) || (event.altKey && key.startsWith('Arrow'))) {
      if (open()) choose(active());
      else controls.show();
    } else if (key === 'Home') next = options[0];
    else if (key === 'End') next = options.at(-1);
    else if (key === 'ArrowDown' || key === 'ArrowUp') {
      const step = key === 'ArrowDown' ? 1 : -1;
      next = options[index + step] ?? (index < 0 ? options.at(-1) : undefined);
    } else if (key.length === 1 && !event.altKey) {
      const letter = prepare(key);
      if (!letter) return;
      prefix = (event.timeStamp - last > 600 || prefix === letter ? '' : prefix) + letter;
      last = event.timeStamp;
      const start = Math.max(0, index + (prefix.length === 1 ? 1 : 0));
      next = options
        .slice(start)
        .concat(options.slice(0, start))
        .find((option) => prepare(option.label).startsWith(prefix));
    } else return;
    event.preventDefault();
    if (next) {
      if (open()) move(next);
      else choose(next);
    }
  };
}

function commit(select, button, option) {
  if (!option || option.selected || option.matches(':disabled')) return;
  select.selectedIndex = option.index;
  for (const type of ['input', 'change']) {
    select.dispatchEvent(new select.ownerDocument.defaultView.Event(type, { bubbles: true }));
  }
  button.textContent = select.selectedOptions[0]?.label ?? '';
}

function highlight(button, list, option) {
  list.querySelector('[data-active]')?.removeAttribute('data-active');
  const row = list.querySelector('[data-index="' + option?.index + '"]');
  if (!row) return button.removeAttribute('aria-activedescendant');
  row.dataset.active = '';
  button.setAttribute('aria-activedescendant', row.id);
  row.scrollIntoView({ block: 'nearest' });
}

function picker(select, button, list, ignoreAccents) {
  let current;
  let stop;
  function move(option) {
    current = option;
    highlight(button, list, option);
  }
  function close() {
    if (!stop) return;
    stop();
    stop = undefined;
    list.hidePopover?.();
    list.hidden = true;
    list.replaceChildren();
    button.setAttribute('aria-expanded', 'false');
    button.removeAttribute('aria-activedescendant');
  }
  function show() {
    button.focus({ preventScroll: true });
    if (isLocked(select)) return;
    renderList(select, list);
    list.hidden = false;
    list.showPopover?.();
    button.setAttribute('aria-expanded', 'true');
    stop = trackList(button, list, close);
    const enabled = choices(select);
    move(enabled.find((option) => option.selected) ?? enabled[0]);
  }
  function choose(option) {
    close();
    if (!isLocked(select)) commit(select, button, option);
  }
  const active = () => (stop ? current : select.selectedOptions[0]);
  const open = () => !!stop;
  keyboard(select, button, { active, open, move, close, show, choose }, ignoreAccents);
  button.onclick = () => (stop ? close() : show());
  list.onmousedown = (event) => event.preventDefault();
  list.onclick = (event) => {
    event.preventDefault();
    const row = event.target.closest('[aria-disabled="false"]');
    if (row) choose(select.options[row.dataset.index]);
  };
  function update() {
    if (!stop) return;
    if (isLocked(select) || select.matches(':disabled')) return close();
    renderList(select, list);
    const enabled = choices(select);
    move(enabled.includes(current) ? current : enabled[0]);
  }
  return { close, update };
}

function sync(select, button, list) {
  button.className = select.className;
  button.style.cssText = select.style.cssText;
  copy(list, 'dir', select.getAttribute('dir'));
  button.hidden = select.hidden;
  button.disabled = select.disabled;
  button.textContent = select.selectedOptions[0]?.label ?? '';
  button.setAttribute('aria-required', String(select.required));
  button.setAttribute('aria-readonly', String(select.getAttribute('aria-readonly') === 'true'));
  copy(button, 'aria-disabled', select.getAttribute('aria-disabled'));
  for (const name of ['aria-invalid', 'aria-describedby', 'aria-errormessage', 'dir', 'title']) {
    copy(button, name, select.getAttribute(name));
  }
  const label = select.labels[0];
  const name = select.getAttribute('aria-label');
  const labelled =
    select.getAttribute('aria-labelledby') ||
    (!name && label ? (label.id ||= list.id + '-label') : null);
  for (const element of [button, list]) {
    copy(element, 'aria-label', name);
    copy(element, 'aria-labelledby', labelled);
  }
}

function listen(select, button, popup, update) {
  const events = new select.ownerDocument.defaultView.AbortController();
  const { signal } = events;
  select.addEventListener('focus', () => button.focus(), { signal });
  select.addEventListener(
    'click',
    (event) => {
      event.preventDefault();
      button.click();
    },
    { signal },
  );
  select.addEventListener('change', update, { signal });
  select.ownerDocument.addEventListener(
    'reset',
    (event) => {
      if (event.target !== select.form) return;
      popup.close();
      globalThis.queueMicrotask(update);
    },
    { signal },
  );
  return events;
}

function mount(select, ignoreAccents) {
  const doc = select.ownerDocument;
  const button = doc.createElement('button');
  const list = doc.createElement('span');
  list.className = 's2g-select-list';
  list.id = 's2g-select-list-' + ++sequence;
  list.setAttribute('role', 'listbox');
  list.hidden = true;
  if (list.showPopover) list.popover = 'manual';
  button.type = 'button';
  button.setAttribute('role', 'combobox');
  button.setAttribute('aria-expanded', 'false');
  button.setAttribute('aria-controls', list.id);
  const tabIndex = select.getAttribute('tabindex');
  const hidden = select.getAttribute('aria-hidden');
  const focused = select.contains(doc.activeElement);
  select.after(button, list);
  select.dataset.s2gProxy = '';
  select.tabIndex = -1;
  select.setAttribute('aria-hidden', 'true');
  button.tabIndex = Number(tabIndex ?? 0);
  const popup = picker(select, button, list, ignoreAccents);
  function update() {
    sync(select, button, list);
    popup.update();
  }
  update();
  if (focused) button.focus();
  const events = listen(select, button, popup, update);
  return {
    update,
    destroy() {
      popup.close();
      events.abort();
      copy(select, 'tabindex', tabIndex);
      copy(select, 'aria-hidden', hidden);
      delete select.dataset.s2gProxy;
      if (doc.activeElement === button) select.focus();
      button.remove();
      list.remove();
    },
  };
}

function copy(element, name, value) {
  if (value === null) element.removeAttribute(name);
  else element.setAttribute(name, value);
}

export function connectSelect(select, { ignoreAccents = false } = {}) {
  const win = select.ownerDocument.defaultView;
  const colors = win.matchMedia('(forced-colors: active)');
  const native = win.CSS.supports('(appearance: base-select) and selector(::picker(select))');
  let fallback;
  function update() {
    const useNative =
      native &&
      !ignoreAccents &&
      !colors.matches &&
      !isLocked(select) &&
      !select.querySelector('option:disabled[data-disabled-reason]');
    if (select.multiple || select.size > 1 || useNative) {
      fallback?.destroy();
      fallback = undefined;
    } else if (fallback) fallback.update();
    else fallback = mount(select, ignoreAccents);
  }
  colors.addEventListener('change', update);
  update();
  return {
    update,
    disconnect() {
      colors.removeEventListener('change', update);
      fallback?.destroy();
    },
  };
}
