import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  test: { exclude: ["**/node_modules/**", ".claude/**"], setupFiles: ["src/test-setup.ts"] },
  server: { port: 1420, strictPort: true },
});
