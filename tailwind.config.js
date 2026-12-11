/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        oled: {
          black: "#000000",
          900: "#0B0D12",
          800: "#161618",
          700: "#1C1C1E",
          600: "#2C2C2E",
          500: "#3A3A3C",
          text: "#FFFFFF",
          muted: "#8E8E93",
        },
        brand: {
          indigo: "#6366F1",
          blue: "#4EA8F5",
          cyan: "#22D3EE",
        },
      },
      fontFamily: {
        sans: [
          "-apple-system",
          "BlinkMacSystemFont",
          "SF Pro Display",
          "Segoe UI",
          "Roboto",
          "Helvetica Neue",
          "sans-serif",
        ],
      },
      boxShadow: {
        glow: "0 0 16px rgba(99, 102, 241, 0.45)",
        "glow-cyan": "0 0 16px rgba(34, 211, 238, 0.40)",
        pill: "0 8px 32px rgba(0, 0, 0, 0.65)",
      },
      keyframes: {
        "slide-in": {
          "0%": { transform: "translateX(100%)" },
          "100%": { transform: "translateX(0)" },
        },
        "slide-up": {
          "0%": { transform: "translateY(100%)" },
          "100%": { transform: "translateY(0)" },
        },
        "fade-in": {
          "0%": { opacity: "0" },
          "100%": { opacity: "1" },
        },
      },
      animation: {
        "slide-in": "slide-in 260ms cubic-bezier(0.32, 0.72, 0, 1)",
        "slide-up": "slide-up 260ms cubic-bezier(0.32, 0.72, 0, 1)",
        "fade-in": "fade-in 200ms ease-out",
      },
    },
  },
  plugins: [],
};
