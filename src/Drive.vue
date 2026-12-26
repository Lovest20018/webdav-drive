<script setup lang="ts">
import { useId } from "vue";
const uid = useId();
</script>

<template>
  <svg class="welcome-art" viewBox="0 0 280 176" aria-hidden="true">
    <defs>
      <linearGradient :id="`${uid}-lid`" x1="0" y1="0" x2=".85" y2="1">
        <stop stop-color="var(--art-lid-top)" />
        <stop offset="1" stop-color="var(--art-lid-bot)" />
      </linearGradient>
      <linearGradient :id="`${uid}-body`">
        <stop stop-color="#19786a" />
        <stop offset=".5" stop-color="#145c53" />
        <stop offset=".51" stop-color="#0d423c" />
        <stop offset="1" stop-color="#104f47" />
      </linearGradient>
      <pattern
        :id="`${uid}-dots`"
        width="14"
        height="14"
        patternUnits="userSpaceOnUse"
      >
        <circle cx="2" cy="2" r="1" fill="var(--art-dot)" />
      </pattern>
    </defs>
    <rect width="280" height="176" :fill="`url(#${uid}-dots)`" opacity=".75" />
    <g
      fill="none"
      stroke="var(--art-line)"
      stroke-width="1.4"
      stroke-linecap="round"
    >
      <path
        d="M16 128l44-23v-8l38-19m84 0 38 22v8l44 23M16 52l48 28m152-2 46-26"
        stroke-dasharray="4 5"
      />
      <g fill="var(--bg-canvas)" stroke-width="2.6">
        <circle cx="17" cy="128" r="3.6" />
        <circle cx="263" cy="131" r="3.6" />
        <circle cx="16" cy="52" r="3.6" />
        <circle cx="262" cy="52" r="3.6" />
      </g>
    </g>
    <path fill="var(--art-shadow)" d="M56 123l84-44 84 44-84 45z" />
    <g
      v-for="i in [2, 1, 0]"
      :key="i"
      :transform="`translate(0 ${i * 26})`"
    >
      <path
        :fill="`url(#${uid}-body)`"
        d="M66 50l74-37 74 37v16q0 5-5 7l-62 31q-7 4-14 0L71 73q-5-2-5-7Z"
      />
      <path
        :fill="i ? 'var(--art-mid-lid)' : `url(#${uid}-lid)`"
        stroke="var(--art-rim)"
        stroke-width="1.3"
        d="M70 46l64-32q6-3 12 0l64 32q8 4 0 9l-64 32q-6 3-12 0L70 55q-8-5 0-9Z"
      />
      <path
        d="M82 67l35 18"
        stroke="rgba(8, 30, 28, 0.55)"
        stroke-width="3.6"
        stroke-linecap="round"
      />
      <path
        d="M184 78l16-8"
        stroke="#4ee7b4"
        stroke-width="3.6"
        stroke-linecap="round"
      />
    </g>
    <g
      transform="translate(140 50) scale(1 .54) rotate(45)"
      fill="none"
      stroke="var(--accent)"
      stroke-width="4.5"
    >
      <rect x="-18" y="-18" width="36" height="36" rx="9" />
      <path d="M-7 0H7M0-7V7" stroke-linecap="round" />
    </g>
  </svg>
</template>
