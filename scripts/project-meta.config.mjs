// Metadata inputs for this repository - unique to threejs-gem-dungeon-editor-live.
//
// This checkout tracks main of github.com/BorisThoris/threejs-gem-dungeon-editor-live,
// which Cloudflare Pages builds into https://threejs-gem-dungeon-editor-git.pages.dev/.
// The slug keeps the portfolio's historical name for that deployment; the app
// itself is the first-person 2.5D pixel-art gem heist, written in Rust.
//
// Everything here is curated by hand. Derived facts (stack, metrics, git,
// screenshots) are computed by scripts/generate-project-meta.mjs, which writes
// project.meta.json. Run it with:
//   npm run meta          regenerate project.meta.json
//   npm run meta:check    fail if project.meta.json is stale
//   npm run meta:refresh  shots -> social -> icons -> meta, for a release

import path from 'node:path';

// Screenshots are captured by the portfolio (npm run capture there). Point
// PORTFOLIO_ROOT elsewhere, or drop images in ./project-media, to override.
const portfolioRoot = process.env.PORTFOLIO_ROOT ?? String.raw`C:\Users\Gaming PC\Desktop\Repos\portfolio`;

export default {
  slug: "threejs-gem-dungeon-editor",
  framework: "wgpu",
  language: "Rust",
  targets: ["web", "desktop"],
  classification: "web-app",

  curated: {
    "title": "Gem Dungeon",
    "subtitle": "Three floors down, and every door out has a price",
    "description": "A first-person 2.5D pixel-art gem heist where everything is made of live pixels. Cut a creature and the pixels past your blade let go, pour through the glass into your purse, crawl home, or stand up as something new. Pay the door in gems, and mind the Warden. Written in Rust on wgpu: one codebase for the desktop and for WebAssembly in the browser.",
    "tags": [
      "Game",
      "FPS",
      "Pixel Art",
      "Rust",
      "wgpu",
      "WebAssembly",
      "Steam"
    ],
    "accent": "#a78bfa",
    "deploymentUrl": "https://threejs-gem-dungeon-editor-git.pages.dev/",
    "localUrl": "http://127.0.0.1:4116/",
    "buildCommand": "npm run build",
    "buildOutput": "dist",
    "runCommand": "npm start",
    "devPort": 4116,
    "showcaseTier": "showcase",
    "showcaseOrder": 4
  },

  // How this project photographs itself (npm run shots): the page plays by itself with ?autoplay, so every
  // picture is a run in progress from the same seed.
  capture: {
    "route": "/?autoplay=600&seed=7",
    "actions": [
      { "type": "waitFor", "target": { "selector": "#load.gone" }, "state": "attached", "timeoutMs": 60000, "label": "wait for the dungeon to load" },
      { "type": "wait", "ms": 34000, "label": "until the Warden has found the bot" }
    ],
    "waitAfterReadyMs": 400,
    // In the Linux VM the browser finds the graphics card only with the flags gpu-chromium-flags prints.
    "browserChannel": "chrome",
    "browserArgs": (process.env.CHROMIUM_FLAGS ?? "").split(" ").filter(Boolean),
    "quality": { "minStd": 8, "minColours": 12 }
  },

  scores: {
    "priorityScore": 90,
    "demoabilityScore": 88,
    "depthScore": 83,
    "polishScore": 80,
    "uniquenessScore": 86,
    "maintenanceScore": 74
  },

  analysisNotes:
    "A ground-up Rust rewrite as a Doom-style 2.5D pixel FPS: creatures and props posed from code and drawn pixel by pixel on the GPU, screens that pour into one another, generated floors, synthesised sound; native and WebAssembly from one codebase, deployed from main.",

  // Where the link-preview card lives: the page head that carries the Open
  // Graph tags, and the static directory the image is published from.
  social: {
    "htmlFile": "index.html",
    "pageTitle": "Gem Dungeon",
    "staticDir": "public",
    "imageName": "og-image.jpg",
    "imageUrlPath": "/og-image.jpg"
  },

  // The icon set is rendered from public/favicon.svg by scripts/generate-app-icons.mjs.
  icons: {
    "background": "#050608",
    "themeColor": "#050608",
    "shortName": "Gem Dungeon"
  },

  // Filmed headless from the real game (crates/game/examples/capture.rs): the bot plays a fixed seed, so the film is
  // the same every time. Needs the graphics card and ffmpeg with NVENC.
  trailers: {
    "dir": "public/trailers",
    "urlPathPrefix": "/trailers",
    "maxBytes": 14680064,
    "items": [
      {
        "id": "run",
        "title": "Gem Dungeon: a run",
        "kind": "trailer",
        "inputs": ["crates", "assets"],
        "build": "npm run film",
        "output": "project-media/.captures/run.mp4",
        "requires": ["cargo", "ffmpeg"],
        "posterAt": 0.9656,
        "maxHeight": 720
      },
      {
        "id": "ether",
        "title": "Gem Dungeon: what everything is made of",
        "kind": "trailer",
        "inputs": ["crates", "assets", "project-media/ether.lab"],
        "build": "npm run film:ether",
        "output": "project-media/.captures/ether.mp4",
        "requires": ["cargo", "ffmpeg"],
        "posterAt": 0.1303,
        "maxHeight": 720
      }
    ]
  },

  media: {
    sourceDir: path.join(portfolioRoot, "public", "project-shots", "threejs-gem-dungeon-editor", "latest"),
    publicPathPrefix: "/project-shots/threejs-gem-dungeon-editor/latest",
    primaryProfile: "card"
  }
};
