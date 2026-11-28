import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;
const stylesDir = fileURLToPath(new URL("./src/styles", import.meta.url));

// https://vite.dev/config/
export default defineConfig({
   plugins: [svelte()],

   css: {
      preprocessorOptions: {
         scss: {
            loadPaths: [stylesDir],
            additionalData: '@use "mixins" as *;\n',
         },
      },
   },

   // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
   // prevent Vite from obscuring rust errors
   clearScreen: false,
   // tauri expects a fixed port, fail if that port is not available
   server: {
      host: host || false,
      port: 1420,
      strictPort: true,
      hmr: host
         ? {
              protocol: "ws",
              host,
              port: 1421,
           }
         : undefined,
      watch: {
         // Rust and mobile build output under src-tauri must not trigger page reloads.
         ignored: ["**/src-tauri/**"],
      },
   },
});
