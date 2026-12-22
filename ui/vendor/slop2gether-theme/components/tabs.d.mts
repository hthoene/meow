export function tabNavigationTarget(
  tab: HTMLButtonElement,
  event: Pick<KeyboardEvent, 'key' | 'altKey' | 'ctrlKey' | 'metaKey'>,
): HTMLButtonElement | undefined;
