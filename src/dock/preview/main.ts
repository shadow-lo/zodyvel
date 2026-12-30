import { mount } from 'svelte';
import '../../styles/base.css';
import '../pixel-dock.css';
import '../flyout/pixel-panel.css';
import Preview from './Preview.svelte';
import { watchLang } from '../../lib/i18n/watch';

watchLang();
mount(Preview, { target: document.getElementById('app')! });
