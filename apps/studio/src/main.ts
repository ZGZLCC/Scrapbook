import '@scrapbook/ui/fonts.css';
import '@scrapbook/ui/styles.css';
import './app.css';
import './gift-dialog.css';
import { mount } from 'svelte';
import App from './App.svelte';

const app = mount(App, {
  target: document.getElementById('app')!,
} as any);

export default app;
