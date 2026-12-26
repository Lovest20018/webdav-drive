<script setup lang="ts">
import { useId } from "vue";
const uid = useId();
</script>

<template>
  <svg
    class="logo-mark"
    viewBox="0 0 256 256"
    fill="none"
    aria-hidden="true"
  >
    <defs>
      <linearGradient
        :id="`${uid}-bg`"
        x1="24"
        y1="18"
        x2="230"
        y2="238"
        gradientUnits="userSpaceOnUse"
      >
        <stop offset="0%" stop-color="#1b937a" />
        <stop offset="50%" stop-color="#0d5b50" />
        <stop offset="100%" stop-color="#083230" />
      </linearGradient>
      <radialGradient :id="`${uid}-glow`" cx="48%" cy="24%" r="64%">
        <stop offset="0%" stop-color="#98f7d6" stop-opacity="0.34" />
        <stop offset="100%" stop-color="#98f7d6" stop-opacity="0" />
      </radialGradient>
      <linearGradient
        :id="`${uid}-rim`"
        x1="30"
        y1="16"
        x2="220"
        y2="240"
        gradientUnits="userSpaceOnUse"
      >
        <stop offset="0%" stop-color="#b2f9e0" stop-opacity="0.62" />
        <stop offset="48%" stop-color="#6dd9b6" stop-opacity="0.18" />
        <stop offset="100%" stop-color="#2ea38a" stop-opacity="0.4" />
      </linearGradient>
      <linearGradient
        :id="`${uid}-cloud`"
        x1="128"
        y1="54"
        x2="128"
        y2="140"
        gradientUnits="userSpaceOnUse"
      >
        <stop offset="0%" stop-color="#ffffff" />
        <stop offset="100%" stop-color="#d4f6ea" />
      </linearGradient>
      <linearGradient
        :id="`${uid}-drive`"
        x1="50"
        y1="152"
        x2="206"
        y2="206"
        gradientUnits="userSpaceOnUse"
      >
        <stop offset="0%" stop-color="#f9fffd" />
        <stop offset="100%" stop-color="#c3eee0" />
      </linearGradient>
      <linearGradient
        :id="`${uid}-led`"
        x1="170"
        y1="169"
        x2="186"
        y2="187"
        gradientUnits="userSpaceOnUse"
      >
        <stop offset="0%" stop-color="#58f2b8" />
        <stop offset="100%" stop-color="#0eb57c" />
      </linearGradient>
    </defs>
    <rect
      x="14"
      y="14"
      width="228"
      height="228"
      rx="56"
      :fill="`url(#${uid}-bg)`"
    />
    <rect
      x="14"
      y="14"
      width="228"
      height="228"
      rx="56"
      :fill="`url(#${uid}-glow)`"
    />
    <rect
      x="16"
      y="16"
      width="224"
      height="224"
      rx="54"
      :stroke="`url(#${uid}-rim)`"
      stroke-width="4"
    />
    <path
      d="M84 139h88c16.569 0 30-13.431 30-30 0-15.495-11.744-28.248-26.82-29.832C169.376 61.61 152.86 49 133.5 49c-21.38 0-39.29 15.134-43.475 35.243C74.883 86.247 63 99.132 63 114.8 63 128.165 72.402 139 84 139Z"
      :fill="`url(#${uid}-cloud)`"
    />
    <path
      d="M111 116l17-16 17 16"
      stroke="#127c68"
      stroke-width="10"
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-opacity="0.88"
    />
    <path
      d="M128 103v30"
      stroke="#127c68"
      stroke-width="10"
      stroke-linecap="round"
      stroke-opacity="0.88"
    />
    <rect
      x="50"
      y="154"
      width="156"
      height="50"
      rx="16"
      :fill="`url(#${uid}-drive)`"
    />
    <rect
      x="70"
      y="174"
      width="76"
      height="10"
      rx="5"
      fill="#0d5248"
      fill-opacity="0.78"
    />
    <circle cx="178" cy="179" r="9.5" :fill="`url(#${uid}-led)`" />
  </svg>
</template>
