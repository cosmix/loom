/// <reference types="vitest/config" />
import { relative } from "node:path";
import { defineConfig, normalizePath, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

function moduleManifest(): Plugin {
  let root: string;
  return {
    name: "loom-module-manifest",
    apply: "build",
    configResolved(config) {
      root = config.root;
    },
    generateBundle(_options, bundle) {
      const modules: Record<string, string[]> = {};
      for (const chunk of Object.values(bundle)) {
        if (chunk.type !== "chunk") continue;
        const ids = new Set<string>();
        for (const [id, info] of Object.entries(chunk.modules)) {
          if (info.renderedLength > 0 && !id.startsWith("\0")) {
            const [path] = id.split("?", 1);
            ids.add(normalizePath(relative(root, path)));
          }
        }
        modules[chunk.fileName] = [...ids].sort();
      }
      const sorted = Object.fromEntries(
        Object.keys(modules)
          .sort()
          .map((file) => [file, modules[file]]),
      );
      this.emitFile({
        type: "asset",
        fileName: ".vite/modules.json",
        source: JSON.stringify(sorted, null, 1) + "\n",
      });
    },
  };
}

export default defineConfig(({ mode }) => ({
  plugins: [react(), tailwindcss(), moduleManifest()],
  resolve: { alias: { "@": import.meta.dirname + "/src" } },
  server: {
    ...(mode === "plan" ? { open: "/plan.html" } : {}),
    proxy: {
      "/api": `http://127.0.0.1:${mode === "plan" ? 7272 : 7373}`,
      "/ws": { target: `ws://127.0.0.1:${mode === "plan" ? 7272 : 7373}`, ws: true },
    },
  },
  build: {
    manifest: true,
    sourcemap: false,
    modulePreload: { polyfill: false },
    rolldownOptions: {
      input: {
        index: import.meta.dirname + "/index.html",
        plan: import.meta.dirname + "/plan.html",
      },
      output: {
        entryFileNames: "assets/[name].js",
        chunkFileNames: "assets/[name].js",
        assetFileNames: "assets/[name][extname]",
        // Vendor groups and the lazy hosted, editor and dialog chunks keep both entries under the
        // 500 kB size warning; only mermaid's lazy elk and shared chunks exceed it, and a vendor
        // group cannot split a single module. Only the lazy editor chunk
        // imports `cm-view` and `cm-lang`, so no entry's initial closure reaches them
        // (the entry rules are checked against .vite/modules.json). A group loads whole for
        // any importer: gather only packages that every importer of the group needs.
        codeSplitting: {
          groups: [
            { name: "react", test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/ },
            { name: "zod", test: /node_modules[\\/]zod[\\/]/ },
            { name: "router", test: /node_modules[\\/]react-router[\\/]/ },
            {
              name: "flow",
              test: /node_modules[\\/](@xyflow[\\/][^\\/]+|@dagrejs[\\/][^\\/]+|d3-[^\\/]+)[\\/]/,
            },
            {
              name: "markdown",
              test: /node_modules[\\/](micromark[^\\/]*|mdast-[^\\/]+|unist-[^\\/]+)[\\/]/,
            },
            {
              name: "cm-view",
              test: new RegExp(
                String.raw`node_modules[\\/](@codemirror[\\/](view|state)|style-mod|w3c-keyname` +
                  String.raw`|crelt|@marijn[\\/]find-cluster-break)[\\/]`,
              ),
            },
            { name: "cm-lang", test: /node_modules[\\/](@codemirror|@lezer)[\\/]/ },
          ],
        },
      },
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    globals: false,
    // Without this, vitest serves every CSS import as "", `?raw` included.
    css: { include: [/\.css\?raw$/] },
  },
}));
