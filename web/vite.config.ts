import { readFileSync } from 'node:fs'
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// the app version lives in core/Cargo.toml only; the spoiler logs read the same value
const cargo = readFileSync(new URL('../core/Cargo.toml', import.meta.url), 'utf8')
const version = /^version = "(.+)"$/m.exec(cargo)?.[1]
if (!version) throw new Error('No version in core/Cargo.toml')

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  define: { __APP_VERSION__: JSON.stringify(version) },
})
