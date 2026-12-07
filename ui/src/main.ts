import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import { device } from './lib/device.svelte';

device.install();

mount(App, { target: document.getElementById('app')! });
