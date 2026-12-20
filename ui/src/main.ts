import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import { device } from './lib/device.svelte';
import { shortcuts } from './lib/shortcuts.svelte';

device.install();
shortcuts.install();

mount(App, { target: document.getElementById('app')! });
