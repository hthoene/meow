export function connectSelect(
  select: HTMLSelectElement,
  options?: { ignoreAccents?: boolean },
): {
  update(): void;
  disconnect(): void;
};
