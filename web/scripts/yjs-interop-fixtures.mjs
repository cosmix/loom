import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import * as Y from "yjs";

const { values } = parseArgs({ options: { out: { type: "string" } } });
const outDir = resolve(values.out ?? "loom/src/plan_server/live/merge/fixtures");

function emojiInsert() {
  const doc = new Y.Doc();
  doc.clientID = 1;
  const text = doc.getText("text");
  text.insert(0, "a😀b");
  text.insert(3, "X");
  return Y.encodeStateAsUpdate(doc);
}

function twoClients() {
  const first = new Y.Doc();
  first.clientID = 1;
  const second = new Y.Doc();
  second.clientID = 2;

  const firstText = first.getText("text");
  firstText.insert(0, "hello world");
  Y.applyUpdate(second, Y.encodeStateAsUpdate(first));

  // Both edits target the shared starting state before either client sees the other's edit.
  firstText.insert(6, "big ");
  second.getText("text").delete(0, 6);
  Y.applyUpdate(first, Y.encodeStateAsUpdate(second));
  return Y.encodeStateAsUpdate(first);
}

mkdirSync(outDir, { recursive: true });
for (const [name, update] of [
  ["emoji_insert.bin", emojiInsert()],
  ["two_clients.bin", twoClients()],
]) {
  const path = join(outDir, name);
  writeFileSync(path, update);
  console.log(path);
}
