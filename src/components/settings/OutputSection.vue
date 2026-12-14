<template>
 <div
 class="bg-base-100 "
 >
 <h2 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2 shrink-0">
 <IconMonitor class="w-5 h-5" /> Output & Pipeline
 </h2>

 <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
 <div class="flex flex-col gap-1.5">
 <span class="text-[10px] text-secondary uppercase font-bold">Folder Output</span>
 <input v-model="settings.config.output_dir" type="text" class="w-full bg-base-200 border border-neutral rounded-none p-3 text-sm font-bold focus:outline-none focus:ring-2 focus:ring-primary " />
 </div>
 <div class="flex flex-col gap-1.5">
 <span class="text-[10px] text-secondary uppercase font-bold">Rasio Output Default</span>
 <select
 v-model="settings.config.output_ratio"
 @change="onRatioChange"
 class="w-full bg-base-200 border border-neutral rounded-none p-3 text-sm font-bold focus:outline-none focus:ring-2 focus:ring-primary cursor-pointer "
 >
 <option value="9:16">9:16 (Shorts)</option>
 <option value="1:1">1:1 (Square)</option>
 <option value="16:9">16:9 (Landscape)</option>
 <option value="original">Original</option>
 </select>
 </div>
 <div class="flex flex-col gap-1.5">
 <span class="text-[10px] text-secondary uppercase font-bold">Lebar Output (px)</span>
 <input v-model.number="settings.config.out_width" type="number" min="0" placeholder="Auto" class="w-full bg-base-200 border border-neutral rounded-none p-3 text-sm font-bold focus:outline-none focus:ring-2 focus:ring-primary " />
 </div>
 <div class="flex flex-col gap-1.5">
 <span class="text-[10px] text-secondary uppercase font-bold">Tinggi Output (px)</span>
 <input v-model.number="settings.config.out_height" type="number" min="0" placeholder="Auto" class="w-full bg-base-200 border border-neutral rounded-none p-3 text-sm font-bold focus:outline-none focus:ring-2 focus:ring-primary " />
 </div>
 </div>
 <p class="text-[10px] text-secondary">
 Folder relatif terhadap folder data aplikasi, atau path absolut. Perubahan berlaku untuk render berikutnya.
 </p>
 </div>
</template>

<script setup lang="ts">
import { useSettingsStore } from "../../stores/settings";
import IconMonitor from "~icons/lucide/monitor";

const settings = useSettingsStore();

const onRatioChange = () => {
 settings.setRatioPreset(settings.config.output_ratio);
};
</script>


