export function tabNavigationTarget(tab, event) {
  if (event.altKey || event.ctrlKey || event.metaKey) return;
  const group = tab.parentElement;
  const list = group.getAttribute('role') === 'presentation' ? group.parentElement : group;
  const vertical = list.getAttribute('aria-orientation') === 'vertical';
  const previous = vertical ? 'ArrowUp' : 'ArrowLeft';
  const next = vertical ? 'ArrowDown' : 'ArrowRight';
  if (![previous, next, 'Home', 'End'].includes(event.key)) return;

  const tabs = Array.from(
    list.querySelectorAll(
      ':scope > [role="tab"]:enabled, :scope > [role="presentation"] > [role="tab"]:enabled',
    ),
  );
  const index = tabs.indexOf(tab);
  if (index < 0) return;
  if (event.key === 'Home') return tabs[0];
  if (event.key === 'End') return tabs.at(-1);

  const reverse =
    !vertical && tab.ownerDocument.defaultView.getComputedStyle(tab).direction === 'rtl';
  const step = event.key === next ? 1 : -1;
  return tabs[(index + (reverse ? -step : step) + tabs.length) % tabs.length];
}
