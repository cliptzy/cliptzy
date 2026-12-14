<template>
  <!-- Akun Sosial -->
 <div class="bg-base-100 border border-neutral p-6 flex flex-col gap-5">
 <h2
 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2 shrink-0"
 >
 <IconLink class="w-5 h-5" /> Akun Sosial
 </h2>
 <div class="flex flex-col gap-3">
 <!-- YouTube -->
 <div
 class="flex flex-col p-4 bg-base-200/60 rounded-none transition-colors  shrink-0"
 >
 <div class="flex items-center justify-between">
 <div class="flex items-center gap-3">
 <div
 class="w-10 h-10 rounded-none bg-base-100 flex items-center justify-center"
 >
 <IconYoutube class="w-5 h-5 text-error" />
 </div>
 <div class="flex flex-col">
 <span
 class="font-bold text-base-content text-sm"
 >YouTube</span
 ><span
 class="text-[10px] font-bold text-secondary"
 >yt-dlp cookies</span
 >
 </div>
 </div>
 <span class="relative flex h-2 w-2"
 ><span
 class="animate-ping absolute inline-flex w-full rounded-none bg-neutral/50 opacity-75"
 ></span
 ><span
 class="relative inline-flex rounded-none h-2 w-2 bg-neutral"
 ></span
 ></span>
 </div>

 <div
 class="mt-4 pt-4 border-t border-neutral  flex flex-col gap-3"
 >
 <div class="flex justify-between items-center">
 <div class="flex flex-col">
 <span
 class="text-xs text-base-content font-bold"
 >Browser Cookies</span
 >
 <select
 v-model="settings.config.browser"
 class="mt-1 bg-base-200  border-none rounded-none py-1.5 px-2 text-[11px] font-bold text-base-content focus:outline-none focus:ring-2 focus:ring-gray-500 cursor-pointer "
 >
 <option value="">Pilih Browser</option>
 <option
 value="chrome"
 :disabled="
 !installedBrowsers.includes('chrome')
 "
 >
 Chrome
 </option>
 <option
 value="edge"
 :disabled="
 !installedBrowsers.includes('edge')
 "
 >
 Edge
 </option>
 <option
 value="firefox"
 :disabled="
 !installedBrowsers.includes('firefox')
 "
 >
 Firefox
 </option>
 <option
 value="brave"
 :disabled="
 !installedBrowsers.includes('brave')
 "
 >
 Brave
 </option>
 <option
 value="opera"
 :disabled="
 !installedBrowsers.includes('opera')
 "
 >
 Opera
 </option>
 <option
 value="vivaldi"
 :disabled="
 !installedBrowsers.includes('vivaldi')
 "
 >
 Vivaldi
 </option>
 <option
 value="safari"
 :disabled="
 !installedBrowsers.includes('safari')
 "
 >
 Safari
 </option>
 </select>
 </div>
 <CButton
 variant="danger"
 :disabled="isTestingCookies"
 @click="testCookies"
 >
 <IconYoutube class="w-3 h-3" />
 {{
 isTestingCookies ? "Testing..." : "Test yt-dlp"
 }}
 </CButton>
 </div>
 </div>
 </div>

 </div>
 </div>


</template>

<script setup lang="ts">
import { ref, onMounted } from "vue";
import { useAppStore } from "../../stores/app";
import { useSettingsStore } from "../../stores/settings";
import { invoke } from "@tauri-apps/api/core";

// Icons
import IconLink from "~icons/lucide/link";
import IconYoutube from "~icons/lucide/youtube";
const appStore = useAppStore();
const settings = useSettingsStore();
const isTestingCookies = ref(false);

const testCookies = async () => {
 if (!settings.config.browser) {
 appStore.addToast({
 type: "error",
 title: "Tidak Ada Browser",
 message: "Silakan pilih browser terlebih dahulu.",
 });
 return;
 }

 isTestingCookies.value = true;
 appStore.addToast({
 type: "info",
 title: "Testing Cookies",
 message:
 "Mencoba fetching video dengan yt-dlp secara penuh. Tunggu sebentar...",
 });

 try {
 const result = await invoke<any>("test_youtube_cookies", {
 browserName: settings.config.browser,
 });
 if (result.valid) {
 appStore.addToast({
 type: "success",
 title: "Cookies Valid",
 message: result.message,
 duration: 5000,
 });
 } else {
 appStore.addToast({
 type: "error",
 title: "Test Gagal",
 message: result.message,
 duration: 8000,
 });
 console.error(result.stderr);
 }
 } catch (err: any) {
 appStore.addToast({
 type: "error",
 title: "Test Error",
 message: err.toString(),
 duration: 5000,
 });
 } finally {
 isTestingCookies.value = false;
 }
};

const installedBrowsers = ref<string[]>([]);

onMounted(async () => {
 try {
 installedBrowsers.value = await invoke<string[]>(
 "get_installed_browsers",
 );
 } catch (e) {
 console.error("Gagal mendapatkan daftar browser:", e);
 }
});


</script>


