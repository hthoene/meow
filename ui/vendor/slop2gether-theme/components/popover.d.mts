export function positionPopover(
  trigger: Pick<HTMLElement, 'getBoundingClientRect'>,
  panel: HTMLElement,
  blockAnchor?: HTMLElement,
): void;
export function connectPopover(
  trigger: HTMLButtonElement,
  panel: HTMLElement,
  anchor?: HTMLElement,
): () => void;
