import { mount } from 'svelte';
import '../styles/base.css';
import './pixel-dock.css';
import Dock from './Dock.svelte';
import { watchLang } from '../lib/i18n/watch';
import { watchFade } from '../lib/fade';

watchLang();
watchFade();
mount(Dock, { target: document.getElementById('app')! });
