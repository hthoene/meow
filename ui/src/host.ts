import type { UiCommand, UiEvent } from './protocol.ts';

/** The channel the browser adds to its own pages. Web pages never get it. */
export interface HostChannel {
  send: (message: string) => void;
  onmessage: ((message: string) => void) | null;
}

declare global {
  interface Window {
    meow?: HostChannel;
  }
}

export type SendCommand = (command: UiCommand) => void;

/** Connects the page to the browser. The state arrives after the page sent `ready`. */
export function connectHost(onEvent: (event: UiEvent) => void): SendCommand {
  const channel = window.meow;
  if (!channel) throw new Error('This page only works inside Meow');
  channel.onmessage = (message) => {
    onEvent(JSON.parse(message) as UiEvent);
  };
  return (command) => {
    channel.send(JSON.stringify(command));
  };
}
