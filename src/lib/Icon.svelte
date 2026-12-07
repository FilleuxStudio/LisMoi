<script lang="ts">
  // Petit jeu d'icônes en trait, dessinées pour LisMoi (pas de dépendance externe).
  let { name, size = 18 }: { name: string; size?: number } = $props();
  const paths: Record<string, string> = {
    read: "M4 5.5C6.5 4 9 4 12 6c3-2 5.5-2 8-.5V19c-2.5-1.5-5-1.5-8 .5-3-2-5.5-2-8-.5z M12 6v13.5",
    voices: "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M6 11a6 6 0 0 0 12 0 M12 17v4",
    settings: "M4 7h10 M18 7h2 M4 17h4 M12 17h8 M16 5v4 M10 15v4",
    play: "M8 5.5v13l11-6.5z",
    pause: "M8 5h3v14H8z M13 5h3v14h-3z",
    stop: "M7 7h10v10H7z",
    prev: "M7 5v14 M18 6l-8 6 8 6z",
    next: "M17 5v14 M6 6l8 6-8 6z",
    file: "M6 3h8l4 4v14H6z M14 3v4h4",
    paste: "M9 4h6v3H9z M7 5.5H5.5V21h13V5.5H17",
    download: "M12 4v11 M7 10l5 5 5-5 M5 20h14",
    edit: "M4 20h4L19 9l-4-4L4 16z",
    trash: "M5 7h14 M9 7V4h6v3 M7 7l1 13h8l1-13",
    plus: "M12 5v14 M5 12h14",
    check: "M5 12.5l4.5 4.5L19 7",
    alert: "M12 4l9 16H3z M12 10v4 M12 17v.5",
    sparkle: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z",
    upload: "M12 20V9 M7 14l5-5 5 5 M5 4h14",
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"
  stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name] ?? ""} fill={name === "play" ? "currentColor" : "none"} />
</svg>
