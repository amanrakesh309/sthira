/** @type {import('tailwindcss').Config} */
// Palette tokens store complete CSS colors. Tailwind cannot infer an alpha
// channel for a var() containing a hex color, so compose opacity explicitly.
const semanticColor = (name) => ({ opacityValue }) => opacityValue === undefined
  ? `var(--sthira-${name})`
  : `color-mix(in srgb, var(--sthira-${name}) calc(${opacityValue} * 100%), transparent)`;

export default {
  darkMode: 'class',
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  theme: {
    extend: {
      colors: {
        // Legacy neutral aliases share the active semantic palette.
        stone: {
          "app": semanticColor("app"),
          "app-dark": semanticColor("app"),
          "card": semanticColor("surface"),
          "card-dark": semanticColor("surface"),
          "border": semanticColor("border"),
          "border-dark": semanticColor("border"),
          "divider": semanticColor("border"),
          "divider-dark": semanticColor("border"),
          "pill": semanticColor("surface-muted"),
          "pill-dark": semanticColor("surface-muted"),
          "pill-hover": semanticColor("surface-raised"),
          "pill-hover-dark": semanticColor("surface-raised"),
          "pill-text": semanticColor("text"),
          "pill-text-dark": semanticColor("text"),
          "dark": semanticColor("primary"),
          "primary": semanticColor("text"),
          "primary-dark": semanticColor("text"),
          "muted": semanticColor("text-muted"),
          "muted-dark": semanticColor("text-muted"),
        },
        epistemic: {
          sage: "#E3EBE3",
          "sage-dark": "#1A2E1A",
          "sage-text": "#2D5A27",
          "sage-text-dark": "#72C968",
          "sage-border": "#CCDCCC",
          "sage-border-dark": "#2B472A",
          slate: "#E4EBF2",
          "slate-dark": "#172738",
          "slate-text": "#2B4C6F",
          "slate-text-dark": "#7BB6F0",
          "slate-border": "#CDE0EE",
          "slate-border-dark": "#263E57",
          amber: "#F9F5EC",
          "amber-dark": "#2D2615",
          "amber-text": "#8C6D1F",
          "amber-text-dark": "#F0C75E",
          "amber-border": "#E5D7B7",
          "amber-border-dark": "#4D4023",
        },
        sthira: {
          app: semanticColor("app"),
          canvas: semanticColor("canvas"),
          surface: semanticColor("surface"),
          "surface-raised": semanticColor("surface-raised"),
          "surface-muted": semanticColor("surface-muted"),
          text: semanticColor("text"),
          "text-muted": semanticColor("text-muted"),
          "text-subtle": semanticColor("text-subtle"),
          border: semanticColor("border"),
          "border-strong": semanticColor("border-strong"),
          primary: semanticColor("primary"),
          "primary-hover": semanticColor("primary-hover"),
          "on-primary": semanticColor("on-primary"),
          "primary-tint": semanticColor("primary-tint"),
          accent: semanticColor("accent"),
          "warning-bg": semanticColor("warning-bg"),
          "warning-text": semanticColor("warning-text"),
          warning: semanticColor("warning-text"),
          danger: semanticColor("danger"),
          focus: semanticColor("focus"),
        }
      },
      fontFamily: {
        sans: [
          'Inter',
          '-apple-system',
          'BlinkMacSystemFont',
          '"Segoe UI"',
          'Roboto',
          'sans-serif'
        ],
        editorial: [
          'Fraunces',
          '"Source Serif 4"',
          'Georgia',
          'serif'
        ],
      },
      borderRadius: {
        'hero': '20px',
        '2xl': '1rem',
        'xl': '0.75rem',
      }
    },
  },
  plugins: [],
}
