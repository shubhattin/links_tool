import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

const config = {
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter(),
    // Read PUBLIC_* vars (e.g. PUBLIC_BETTER_AUTH_URL) from the repo-root .env shared with the API
    env: { dir: '..' },
    prerender: {
      entries: ['/']
    }
  }
};

export default config;
