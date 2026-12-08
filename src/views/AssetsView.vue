<template>
  <div class="h-full w-full flex flex-col overflow-hidden bg-base-100">
    <header class="px-8 pt-8 pb-4 shrink-0 border-b border-neutral">
      <h1 class="text-2xl font-black tracking-tight text-base-content">Aset</h1>
      <p class="text-xs text-secondary mt-1">
        Kelola SFX, VFX, dan B-roll untuk pipeline render Cliptzy.
      </p>
      <nav class="flex gap-1 mt-5">
        <button
          v-for="tab in tabs"
          :key="tab.id"
          @click="active = tab.id"
          class="px-4 py-2 text-xs font-bold rounded-none transition-colors border-b-2"
          :class="active === tab.id
            ? 'border-primary text-base-content bg-base-200'
            : 'border-transparent text-secondary hover:text-base-content hover:bg-base-200/50'"
        >
          {{ tab.label }}
        </button>
      </nav>
    </header>

    <main class="flex-1 overflow-y-auto custom-scrollbar p-8">
      <div class="max-w-5xl">
        <component :is="activeComponent" />
      </div>
    </main>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import SfxPanel from "../components/assets/SfxPanel.vue";
import VfxPanel from "../components/assets/VfxPanel.vue";
import BrollPanel from "../components/assets/BrollPanel.vue";

const tabs = [
  { id: "sfx", label: "SFX", component: SfxPanel },
  { id: "vfx", label: "VFX", component: VfxPanel },
  { id: "broll", label: "B-Roll", component: BrollPanel },
] as const;

const active = ref<(typeof tabs)[number]["id"]>("sfx");
const activeComponent = computed(
  () => tabs.find((t) => t.id === active.value)?.component ?? SfxPanel,
);
</script>
