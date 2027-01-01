import tailwindcss from "@tailwindcss/vite";
import VueI18nPlugin from "@intlify/unplugin-vue-i18n/vite";
import vue from "@vitejs/plugin-vue";
import { fileURLToPath } from "node:url";
import { defineConfig, loadEnv } from "vite";

export default defineConfig(({ mode }) => {
    const env = loadEnv(mode, ".", "DAWNPLANE_");
    const proxy = {
        "/api": env.DAWNPLANE_API_TARGET || "http://127.0.0.1:3000",
    };
    return {
        plugins: [
            vue(),
            VueI18nPlugin({
                include: fileURLToPath(
                    new URL("./src/locales/**", import.meta.url),
                ),
            }),
            tailwindcss(),
        ],
        resolve: {
            alias: {
                "@": fileURLToPath(new URL("./src", import.meta.url)),
            },
        },
        server: { proxy },
        preview: { proxy },
    };
});
