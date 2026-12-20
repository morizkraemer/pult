import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import { device } from './lib/device.svelte';
import { shortcuts } from './lib/shortcuts.svelte';

device.install();
shortcuts.install();

mount(App, { target: document.getElementById('app')! });
// PROTOTYPE hook for the layout mockup screenshots (remove before merge).
import { screens } from './lib/screen.svelte';
import { ui } from './lib/ui.svelte';
(window as unknown as Record<string, unknown>).__pult = { screens, ui };
