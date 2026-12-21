<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>omayt</title>
  <desc>omayt's stylized YouTube TUI logo in the theme's colors: a YouTube-proportioned terminal frame with window dots and a bold play-prompt (▶_) cutout, with a hard shadow.</desc>
  <defs>
    <linearGradient id="main" x1="0" y1="0" x2="1" y2="1">
      <stop stop-color="{{ icon_main }}"/>
      <stop offset="1" stop-color="{{ icon_main_end }}"/>
    </linearGradient>
  </defs>
  <g transform="translate(256 256) scale(1.2) translate(-256 -256)">
    <!-- The logo's own drawing, on its 24 unit square. -->
    <g transform="translate(88 88) scale(14)">
      <!-- Hard shadow silhouette. -->
      <rect x="0" y="3.1" width="24" height="18.5" rx="3.8" fill="{{ icon_shadow }}"/>
      <!-- Main YouTube-proportioned terminal body. -->
      <rect x="0" y="2.5" width="24" height="18.5" rx="3.8" fill="url(#main)"/>
      <!-- Subtle top terminal header bar divider. -->
      <path d="M0 7.2h24" stroke="{{ icon_shadow }}" stroke-width="0.65" stroke-opacity="0.35"/>
      <!-- TUI window dots (top-left). -->
      <circle cx="3.2" cy="5.0" r="0.85" fill="{{ icon_paper }}" fill-opacity="0.95"/>
      <circle cx="5.7" cy="5.0" r="0.85" fill="{{ icon_paper }}" fill-opacity="0.72"/>
      <circle cx="8.2" cy="5.0" r="0.85" fill="{{ icon_paper }}" fill-opacity="0.5"/>
      <!-- Stylized YouTube Play + TUI cursor prompt (▶_). -->
      <path d="M6.4 10.2c0-.55.6-.88 1.07-.6l5.65 3.35c.46.27.46.93 0 1.2L7.47 17.5c-.47.28-1.07-.05-1.07-.6v-6.7Z" fill="{{ icon_paper }}"/>
      <rect x="14.2" y="15.7" width="4.4" height="1.8" rx="0.7" fill="{{ icon_paper }}"/>
    </g>
  </g>
</svg>
