<script setup lang="ts">
import { computed, ref, onMounted } from "vue";
import { useRoute } from "vue-router";

import { invoke } from "@tauri-apps/api/core";
import AppShell from "./components/AppShell.vue";
import BlankLayout from "./layouts/BlankLayout.vue";
import { startAutoUpdateCheck } from "./composables/useUpdater";

const route = useRoute();

interface SystemSpecs {
    meets_requirements: boolean;
    current_memory_gb: number;
    required_memory_gb: number;
    current_cpu_cores: number;
    required_cpu_cores: number;
    missing_reasons: string[];
}

const specs = ref<SystemSpecs | null>(null);

onMounted(async () => {
    try {
        const settingsStore = (await import('./stores/settings')).useSettingsStore();
        await settingsStore.loadFromBackend();
        specs.value = await invoke<SystemSpecs>("check_system_specs");
    } catch (error) {
        console.error("Failed to get system specs or settings:", error);
    }
    startAutoUpdateCheck();
});

const closeApp = async () => {
    await invoke("exit_app", { code: 1 });
};

const layout = computed(() => {
    return route.name === "login" ? BlankLayout : AppShell;
});
</script>

<template>
    <div
        v-if="specs && !specs.meets_requirements"
        class="fixed inset-0 z-[10000] bg-base-100/90 backdrop-blur-md flex items-center justify-center p-6"
    >
        <div
            class="bg-base-200 rounded-none p-8 max-w-md w-full shadow-lg"
        >
            <div
                class="flex items-center justify-center w-16 h-16 rounded-none bg-error/10 text-error mb-6 mx-auto"
            >
                <svg
                    xmlns="http://www.w3.org/2000/svg"
                    width="32"
                    height="32"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                >
                    <path
                        d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"
                    />
                    <path d="M12 9v4" />
                    <path d="M12 17h.01" />
                </svg>
            </div>

            <h2 class="text-xl font-display font-bold text-base-content text-center mb-2">
                Spesifikasi Minimal Tidak Terpenuhi
            </h2>
            <p class="text-sm text-base-content/70 text-center mb-6">
                Aplikasi ini membutuhkan spesifikasi tertentu untuk menjalankan proses AI secara optimal. Silakan periksa persyaratan sistem kami.
            </p>

            <div
                class="bg-base-100 rounded-none p-4 mb-6 border border-neutral"
            >
                <ul class="space-y-2">
                    <li
                        v-for="reason in specs.missing_reasons"
                        :key="reason"
                        class="flex items-start gap-2 text-sm text-error"
                    >
                        <span class="text-error/80 mt-0.5">•</span>
                        <span>{{ reason }}</span>
                    </li>
                </ul>
            </div>

            <button
                @click="closeApp"
                class="w-full py-3 bg-error hover:bg-error/80 text-error-content font-medium rounded-none transition-colors duration-150 active:scale-[0.97]"
            >
                Keluar dari Aplikasi
            </button>
        </div>
    </div>

    <div v-else>
        <component :is="layout" />
    </div>
</template>


