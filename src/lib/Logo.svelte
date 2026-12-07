<script lang="ts">
  // Logo LisMoi : des lignes de texte ; celle qui passe sous la réglette de lecture devient une onde sonore.
  let { size = 24 }: { size?: number } = $props();
  const uid = Math.random().toString(36).slice(2, 8); // identifiants uniques si le logo apparaît plusieurs fois
</script>

<svg width={size} height={size} viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <defs>
    <linearGradient id="lm-g-{uid}" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#4BE592"/>
      <stop offset="1" stop-color="#18A85B"/>
    </linearGradient>
    <linearGradient id="lm-r-{uid}" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#FFE68F"/>
      <stop offset="1" stop-color="#FFD45C"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="60" height="60" rx="16" fill="url(#lm-g-{uid})"/>
  <rect x="13" y="15" width="30" height="5" rx="2.5" fill="#fff" opacity=".95"/>
  <rect x="13" y="44" width="22" height="5" rx="2.5" fill="#fff" opacity=".95"/>
  <rect x="8" y="25.5" width="48" height="13" rx="6.5" fill="url(#lm-r-{uid})"/>
  <rect x="13" y="29.5" width="11" height="5" rx="2.5" fill="#10261A"/>
  <g fill="#10261A">
    <rect x="27.5" y="29.0" width="3.6" height="6" rx="1.8"/>
    <rect x="33" y="27.0" width="3.6" height="10" rx="1.8"/>
    <rect x="38.5" y="28.5" width="3.6" height="7" rx="1.8"/>
    <rect x="44" y="27.0" width="3.6" height="10" rx="1.8"/>
    <rect x="49.5" y="29.5" width="3.6" height="5" rx="1.8"/>
  </g>
</svg>
