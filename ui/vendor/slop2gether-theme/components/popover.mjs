export function positionPopover(trigger, panel, blockAnchor) {
  const doc = panel.ownerDocument;
  const win = doc.defaultView;
  const viewport = win.visualViewport;
  const x = viewport?.offsetLeft ?? 0;
  const y = viewport?.offsetTop ?? 0;
  const width = viewport?.width ?? doc.documentElement.clientWidth;
  const height = viewport?.height ?? doc.documentElement.clientHeight;
  const anchor = trigger.getBoundingClientRect();
  const bounds = blockAnchor?.getBoundingClientRect() ?? anchor;
  const style = win.getComputedStyle(panel);
  const gap = parseFloat(style.paddingTop) / 2;
  panel.style.maxWidth = Math.max(0, width - 2 * gap) + 'px';

  const above = bounds.top - y - 2 * gap;
  const below = y + height - bounds.bottom - 2 * gap;
  const fullHeight = panel.scrollHeight + panel.offsetHeight - panel.clientHeight;
  const flip = below < fullHeight && above > below;
  const available = flip ? above : below;
  // Allow overlap only if neither side can fit a control and its padding.
  const limit = available < anchor.height + 4 * gap ? height : available;
  panel.style.maxHeight = Math.min(limit, height - 2 * gap) + 'px';
  const left = style.direction === 'rtl' ? anchor.right - panel.offsetWidth : anchor.left;
  const top = flip ? bounds.top - panel.offsetHeight - gap : bounds.bottom + gap;
  panel.style.left = Math.max(x + gap, Math.min(left, x + width - panel.offsetWidth - gap)) + 'px';
  panel.style.top = Math.max(y + gap, Math.min(top, y + height - panel.offsetHeight - gap)) + 'px';
}

export function connectPopover(trigger, panel, anchor = trigger) {
  const doc = panel.ownerDocument;
  const win = doc.defaultView;
  const blockAnchor = trigger.closest('[data-s2g-popover-anchor]');
  const update = () => {
    if (!panel.matches(':popover-open')) return;
    if (!trigger.getClientRects().length) panel.hidePopover();
    else positionPopover(anchor, panel, blockAnchor);
  };
  const observer = new win.ResizeObserver(update);
  function leave(event) {
    if (event.target !== trigger && !panel.contains(event.target)) panel.hidePopover();
  }
  function stop() {
    observer.disconnect();
    doc.removeEventListener('focusin', leave);
    doc.removeEventListener('scroll', update, true);
    win.removeEventListener('resize', update);
    win.visualViewport?.removeEventListener('resize', update);
    win.visualViewport?.removeEventListener('scroll', update);
  }
  function toggle(event) {
    if (event.newState === 'closed') return stop();
    trigger.focus({ preventScroll: true });
    observer.observe(trigger);
    if (anchor !== trigger) observer.observe(anchor);
    observer.observe(panel);
    if (blockAnchor) observer.observe(blockAnchor);
    doc.addEventListener('focusin', leave);
    doc.addEventListener('scroll', update, true);
    win.addEventListener('resize', update);
    win.visualViewport?.addEventListener('resize', update);
    win.visualViewport?.addEventListener('scroll', update);
  }
  panel.addEventListener('beforetoggle', toggle);
  return () => {
    stop();
    panel.removeEventListener('beforetoggle', toggle);
  };
}
