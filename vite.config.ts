import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  root: "ui",
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true, target: "safari16" },
  test: { root: ".", include: ["ui/src/**/*.test.ts", "ui/src/**/*.test.tsx"] },
});
