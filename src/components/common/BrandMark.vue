<script setup lang="ts">
import { useId } from "vue";

const uid = useId();
const bgId = `tp-bg-${uid}`;
const auraId = `tp-aura-${uid}`;
const strokeId = `tp-stroke-${uid}`;
</script>

<template>
  <svg
    class="tp-brand-svg"
    viewBox="0 0 1024 1024"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <defs>
      <radialGradient :id="bgId" cx="50%" cy="50%" r="52%" fx="50%" fy="50%">
        <stop offset="0%" stop-color="#221F70" />
        <stop offset="44%" stop-color="#151536" />
        <stop offset="76%" stop-color="#101321" />
        <stop offset="100%" stop-color="#0D111A" />
      </radialGradient>
      <radialGradient :id="auraId" cx="51%" cy="51%" r="34%" fx="51%" fy="51%">
        <stop offset="0%" stop-color="#6D71EC" stop-opacity="0.24" />
        <stop offset="55%" stop-color="#3B99F0" stop-opacity="0.08" />
        <stop offset="100%" stop-color="#0D111A" stop-opacity="0" />
      </radialGradient>
      <linearGradient
        :id="strokeId"
        x1="170"
        y1="512"
        x2="854"
        y2="512"
        gradientUnits="userSpaceOnUse"
      >
        <stop offset="0%" stop-color="#00E5FC" />
        <stop offset="28%" stop-color="#2DA9EF" />
        <stop offset="52%" stop-color="#6D71EC" />
        <stop offset="75%" stop-color="#B64CC6" />
        <stop offset="100%" stop-color="#FF2D94" />
      </linearGradient>
    </defs>

    <rect width="1024" height="1024" :fill="`url(#${bgId})`" />
    <rect width="1024" height="1024" :fill="`url(#${auraId})`" />

    <g transform="translate(512 512) scale(1.1) translate(-512 -512)">
      <g
        fill="none"
        :stroke="`url(#${strokeId})`"
        stroke-width="46"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path d="M 188 429 L 274 512 L 188 595" />
        <path d="M 346 512 L 404 512 L 458 356 L 526 667 L 591 429 L 632 512 L 692 512" />
        <path d="M 736 595 L 836 595" />
      </g>
    </g>
  </svg>
</template>

<style scoped>
.tp-brand-svg {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
