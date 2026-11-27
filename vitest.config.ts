import { svelte } from "@sveltejs/vite-plugin-svelte";
import path from "node:path";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  resolve: {
    alias: {
      $lib: path.resolve(import.meta.dirname, "src/lib"),
      $app: path.resolve(
        import.meta.dirname,
        "node_modules/@sveltejs/kit/src/runtime/app",
      ),
    },
    conditions: ["browser"],
  },
  test: {
    environment: "jsdom",
  },
});
