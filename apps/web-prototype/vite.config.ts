import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: { host: "0.0.0.0", port: 5173 },
  preview: { host: "0.0.0.0", port: 4173 },
  build: {
    target: "es2020",
    // Vite 8's default CSS minifier is a native addon that cannot load on
    // this Android ARM64 build host. Shipping readable CSS is an acceptable
    // trade for a prototype; a deploy pipeline can minify it elsewhere.
    cssMinify: false,
  },
});
