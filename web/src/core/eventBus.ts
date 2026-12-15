import type { EventMap } from '../sdk';

type AnyCallback = (payload: never) => void;

export class TypedEventBus {
  private listeners = new Map<keyof EventMap, Set<AnyCallback>>();

  on<K extends keyof EventMap>(event: K, cb: (payload: EventMap[K]) => void): () => void {
    let set = this.listeners.get(event);
    if (!set) {
      set = new Set();
      this.listeners.set(event, set);
    }
    const wrapped = cb as AnyCallback;
    set.add(wrapped);
    return () => {
      set?.delete(wrapped);
    };
  }

  emit<K extends keyof EventMap>(event: K, payload: EventMap[K]): void {
    const set = this.listeners.get(event);
    if (!set) return;
    for (const cb of [...set]) {
      (cb as (p: EventMap[K]) => void)(payload);
    }
  }
}
