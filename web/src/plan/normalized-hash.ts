import { digest } from "lib0/hash/sha256";

/**
 * Matches planning::sections::normalized_hash, including the final newline state. It is
 * synchronous and avoids `crypto.subtle`, which exists only in secure contexts, while the server
 * serves plain HTTP on LAN binds.
 */
export function normalizedHash(text: string): string {
  const normalized = text
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.replace(/[ \t]+$/g, ""))
    .join("\n");
  const bytes = digest(new TextEncoder().encode(normalized));
  return "sha256:" + Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}
