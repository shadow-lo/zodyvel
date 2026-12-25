import { mount } from 'svelte';
import '../../styles/base.css';
import '../pixel-dock.css';
import '../flyout/pixel-panel.css';
import Preview from './Preview.svelte';

mount(Preview, { target: document.getElementById('app')! });
