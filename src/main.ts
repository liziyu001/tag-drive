import { mount } from 'svelte';
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import App from './App.svelte';
import QuickTag from './QuickTag.svelte';
import './app.css';

const target = document.querySelector('#app');
if (!target) throw new Error('The application root is missing.');

const quickTag = isTauri() && getCurrentWindow().label === 'quick-tag';
mount(quickTag ? QuickTag : App, { target });
