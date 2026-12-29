import { defineConfig } from 'vite';
import { pages } from './pages';

export default defineConfig({
  plugins: [pages()],
  build: { target: 'es2023', rollupOptions: { input: { en: 'index.html', zh: 'zh/index.html', de: 'de/index.html' } } },
});
