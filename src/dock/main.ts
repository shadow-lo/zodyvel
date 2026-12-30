import { mount } from 'svelte';
import '../styles/base.css';
import './pixel-dock.css';
import Dock from './Dock.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(Dock, { target: document.getElementById('app')! });
