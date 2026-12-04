const EDITS = "edits";

export function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open("loom-live", 1);
    let blocked = false;
    request.onupgradeneeded = () => {
      try {
        request.result.createObjectStore(EDITS);
      } catch (error) {
        reject(error);
      }
    };
    request.onblocked = () => {
      blocked = true;
      reject(new Error("Offline draft storage is blocked"));
    };
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const db = request.result;
      db.onversionchange = () => db.close();
      if (blocked) db.close();
      else resolve(db);
    };
  });
}

export function transact<T>(
  db: IDBDatabase,
  mode: IDBTransactionMode,
  operation: (edits: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(EDITS, mode);
    const request = operation(tx.objectStore(EDITS));
    tx.oncomplete = () => resolve(request.result);
    tx.onabort = () => reject(tx.error);
  });
}
