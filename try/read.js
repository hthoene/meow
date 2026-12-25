// Returns what the website of this page stored, as JSON. Runs in an empty page of the website.
async (withDatabases) => {
  const objects = new Map();
  let lost = 0;
  let paused = performance.now();
  // Pages of the website can share the thread, so they get their turn as well.
  const pause = async () => {
    if (performance.now() - paused < 8) return;
    await new Promise((resolve) => setTimeout(resolve));
    paused = performance.now();
  };
  const done = (request) =>
    new Promise((resolve, reject) => {
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
  const encodeBytes = async (content) => {
    const bytes = new Uint8Array(await new Blob([content]).arrayBuffer());
    let text = '';
    for (let start = 0; start < bytes.length; start += 32768) {
      text += String.fromCharCode(...bytes.subarray(start, start + 32768));
      await pause();
    }
    return btoa(text);
  };
  const encodeAll = async (values) => {
    const encoded = [];
    for (const value of values) encoded.push(await encode(value));
    return encoded;
  };
  const encodeSimple = (value) => {
    if (value === undefined) return { type: 'undefined' };
    if (typeof value === 'bigint') return { type: 'bigint', value: String(value) };
    const isPlain = typeof value !== 'number' || (Number.isFinite(value) && !Object.is(value, -0));
    if (isPlain) return { type: 'json', value };
    return { type: 'number', value: Object.is(value, -0) ? '-0' : String(value) };
  };
  // An object can appear several times, also inside of itself.
  const encode = async (value) => {
    if (value === null || typeof value !== 'object') return encodeSimple(value);
    if (objects.has(value)) return { type: 'known', value: objects.get(value) };
    const id = objects.size;
    objects.set(value, id);
    const kind = Object.prototype.toString.call(value).slice(8, -1);
    const content = await encodeObject(kind, value);
    if (content) return { ...content, id };
    lost += 1;
    return { type: 'lost', id };
  };
  const encodeObject = async (kind, value) => {
    await pause();
    if (ArrayBuffer.isView(value)) return { type: 'view', kind, value: await encodeBytes(value) };
    switch (kind) {
      case 'Date':
        return { type: 'date', value: value.getTime() };
      case 'RegExp':
        return { type: 'pattern', value: [value.source, value.flags] };
      case 'ArrayBuffer':
        return { type: 'buffer', value: await encodeBytes(value) };
      case 'Blob':
      case 'File':
        return {
          type: 'file',
          name: value.name,
          mime: value.type,
          at: value.lastModified,
          value: await encodeBytes(value),
        };
      case 'Map':
        return { type: 'map', value: await encodeAll([...value].flat()) };
      case 'Set':
        return { type: 'set', value: await encodeAll(value) };
      case 'Array':
        return { type: 'list', value: await encodeAll(value) };
      case 'Object':
        return {
          type: 'object',
          names: Object.keys(value),
          value: await encodeAll(Object.values(value)),
        };
      case 'CryptoKey': {
        if (!value.extractable) return null;
        const key = await crypto.subtle.exportKey('jwk', value);
        return { type: 'key', value: [key, { ...value.algorithm }, value.usages] };
      }
      default:
        return null;
    }
  };
  const describeStore = (store) => ({
    name: store.name,
    keyPath: store.keyPath,
    autoIncrement: store.autoIncrement,
    indexes: [...store.indexNames].map((name) => {
      const { keyPath, unique, multiEntry } = store.index(name);
      return { name, keyPath, unique, multiEntry };
    }),
  });
  const readDatabase = async ({ name }) => {
    const database = await done(indexedDB.open(name));
    database.onversionchange = () => database.close();
    const names = [...database.objectStoreNames];
    const { version } = database;
    let stores = [];
    if (names.length > 0) {
      const transaction = database.transaction(names);
      stores = await Promise.all(
        names.map(async (name) => {
          const store = transaction.objectStore(name);
          const description = describeStore(store);
          const [keys, values] = await Promise.all([
            done(store.getAllKeys()),
            done(store.getAll()),
          ]);
          return { ...description, keys, values };
        }),
      );
    }
    database.close();
    for (const store of stores) {
      store.keys = await encodeAll(store.keys);
      store.values = await encodeAll(store.values);
    }
    return { name, version, stores };
  };
  const databases = [];
  if (withDatabases) {
    for (const database of await indexedDB.databases()) {
      databases.push(await readDatabase(database));
    }
  }
  const items = Object.entries(localStorage).sort(([one], [other]) => (one < other ? -1 : 1));
  return JSON.stringify({ origin: location.origin, items, databases, lost });
};
