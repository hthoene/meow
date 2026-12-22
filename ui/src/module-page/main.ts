/** Runs in the pages of modules before anything else in them. */
import { applyAppearance } from '../appearance.ts';
import type { Appearance } from '../protocol.ts';

type Listener = (value: unknown) => void;
type Message = { appearance: Appearance } | { message: unknown };

const channel = window.meow;
const listeners: Listener[] = [];
/** What arrives before the page listens. */
const waiting: unknown[] = [];

const appearance = document.currentScript?.dataset['appearance'];
if (appearance) applyAppearance(JSON.parse(appearance) as Appearance);

if (channel) {
  const api = {
    postMessage: (value: unknown) => {
      channel.send(JSON.stringify(value ?? null));
    },
    onMessage: (listener: Listener) => {
      listeners.push(listener);
      for (const value of waiting.splice(0)) listener(value);
    },
  };
  Object.defineProperty(api, 'onmessage', { value: receive });
  Object.defineProperty(window, 'meow', { value: api });
}

function receive(text: string): void {
  const message = JSON.parse(text) as Message;
  if ('appearance' in message) applyAppearance(message.appearance);
  else if (listeners.length === 0) waiting.push(message.message);
  else for (const listener of listeners) listener(message.message);
}
