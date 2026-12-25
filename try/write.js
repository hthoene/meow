// Stores what `read.js` returned. Runs in an empty page of the same website, which stored nothing yet.
async ({ items, databases }) => {
  const objects = new Map();
  const done = (request) =>
    new Promise((resolve, reject) => {
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
  const decodeBytes = (text) => Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));
  const decodeView = (kind, buffer) =>
    kind === 'DataView' ? new DataView(buffer) : new globalThis[kind](buffer);
  const decodeFile = ({ name, mime: type, at, value }) => {
    const content = [decodeBytes(value)];
    return name === undefined
      ? new Blob(content, { type })
      : new File(content, name, { type, lastModified: at });
  };
  const decodeAll = async (values) => {
    const decoded = [];
    for (const value of values) decoded.push(await decode(value));
    return decoded;
  };
  const decode = async (encoded) => {
    const { type, id, value } = encoded;
    const keep = (object) => {
      objects.set(id, object);
      return object;
    };
    switch (type) {
      case 'json':
        return value;
      case 'number':
        return Number(value);
      case 'bigint':
        return BigInt(value);
      case 'known':
        return objects.get(value);
      case 'date':
        return keep(new Date(value));
      case 'pattern':
        return keep(new RegExp(...value));
      case 'buffer':
        return keep(decodeBytes(value).buffer);
      case 'view':
        return keep(decodeView(encoded.kind, decodeBytes(value).buffer));
      case 'file':
        return keep(decodeFile(encoded));
      case 'key': {
        const [key, algorithm, usages] = value;
        return keep(await crypto.subtle.importKey('jwk', key, algorithm, true, usages));
      }
      case 'map': {
        const map = keep(new Map());
        for (let index = 0; index < value.length; index += 2) {
          map.set(await decode(value[index]), await decode(value[index + 1]));
        }
        return map;
      }
      case 'set': {
        const set = keep(new Set());
        for (const entry of value) set.add(await decode(entry));
        return set;
      }
      case 'list': {
        const list = keep([]);
        for (const entry of value) list.push(await decode(entry));
        return list;
      }
      case 'object': {
        const object = keep({});
        for (const [index, name] of encoded.names.entries()) {
          object[name] = await decode(value[index]);
        }
        return object;
      }
      default:
        return undefined;
    }
  };
  // Without a value that could not be read, the website creates a new one.
  const decodeRows = async ({ keys, values }) => {
    const rows = [];
    for (const [index, key] of keys.entries()) {
      const value = values[index];
      const row = [await decode(key), await decode(value)];
      if (value.type !== 'lost') rows.push(row);
    }
    return rows;
  };
  const create = (database, stores) => {
    for (const { name, keyPath, autoIncrement, indexes } of stores) {
      const store = database.createObjectStore(name, { keyPath, autoIncrement });
      for (const { name, keyPath, ...options } of indexes) {
        store.createIndex(name, keyPath, options);
      }
    }
  };
  const writeDatabase = async ({ name, version, stores }) => {
    const rows = [];
    for (const store of stores) rows.push(await decodeRows(store));
    const request = indexedDB.open(name, version);
    request.onupgradeneeded = () => create(request.result, stores);
    const database = await done(request);
    if (stores.length > 0) {
      const names = stores.map((store) => store.name);
      const transaction = database.transaction(names, 'readwrite');
      for (const [index, { name, keyPath }] of stores.entries()) {
        const store = transaction.objectStore(name);
        for (const [key, value] of rows[index]) {
          if (keyPath === null) store.put(value, key);
          else store.put(value);
        }
      }
      await new Promise((resolve, reject) => {
        transaction.oncomplete = resolve;
        transaction.onabort = () => reject(transaction.error);
      });
    }
    database.close();
  };
  for (const [name, value] of items) localStorage.setItem(name, value);
  for (const database of databases) await writeDatabase(database);
  return location.origin;
};
